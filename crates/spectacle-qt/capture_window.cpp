#include "capture_window.h"

#include <QColor>
#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QImage>
#include <QPainter>
#include <QHoverEvent>
#include <QKeyEvent>
#include <QMetaObject>
#include <QMouseEvent>
#include <QPalette>
#include <QShortcut>
#include <QQuickItem>
#include <QQmlComponent>
#include <QStyleHints>
#include <QVariant>
#include <cmath>

#include "spectacle-qt/src/selection.cxxqt.h"

#ifdef SPECTACLE_QT_KF6_I18N
#include <KLocalizedQmlContext>
#include <KLocalizedString>
#endif

namespace {
bool platformIsX11()
{
    const QString name = QGuiApplication::platformName();
    if (name.contains(QStringLiteral("xcb")) || name.contains(QStringLiteral("x11"))) {
        return true;
    }
    if (name.contains(QStringLiteral("offscreen")) || name.contains(QStringLiteral("wayland"))
        || name.contains(QStringLiteral("minimal"))) {
        return false;
    }
    return !qEnvironmentVariableIsSet("WAYLAND_DISPLAY") && qEnvironmentVariableIsSet("DISPLAY");
}

spectacle_qt::SelectionEditor *selectionEditor(QObject *object)
{
    return qobject_cast<spectacle_qt::SelectionEditor *>(object);
}
}

CaptureWindow::CaptureWindow(QWindow *parent)
    : QQuickView(new QQmlEngine(), parent)
{
    Qt::WindowFlags windowFlags = Qt::Window | Qt::FramelessWindowHint | Qt::NoDropShadowWindowHint;
#if QT_VERSION >= QT_VERSION_CHECK(6, 12, 0)
    windowFlags |= Qt::ExpandedClientAreaHint;
#else
    windowFlags |= Qt::MaximizeUsingFullscreenGeometryHint;
#endif
    setFlags(windowFlags);
    setColor(Qt::transparent);

    // Atalhos como em CaptureWindow/ViewerWindow do C++.
    new QShortcut(QKeySequence::Save, this, this, &CaptureWindow::save);
    new QShortcut(QKeySequence::SaveAs, this, this, &CaptureWindow::saveAs);
    new QShortcut(QKeySequence::Copy, this, this, &CaptureWindow::copyImage);
    new QShortcut(QKeySequence::Print, this, this, &CaptureWindow::showPrintDialog);

    m_engine = qobject_cast<QQmlEngine *>(engine());
#ifdef SPECTACLE_QT_KF6_I18N
    static const bool i18nDomainSet = [] {
        KLocalizedString::setApplicationDomain(QByteArrayLiteral("spectacle"));
        return true;
    }();
    Q_UNUSED(i18nDomainSet);
    auto *i18nContext = new KLocalizedQmlContext(m_engine);
    m_engine->rootContext()->setContextObject(i18nContext);
    QQmlEngine::setContextForObject(i18nContext, m_engine->rootContext());
#else
    m_engine->rootContext()->setContextObject(new I18nContext(m_engine));
#endif
    m_context = new QQmlContext(m_engine->rootContext(), this);
    m_context->setContextProperty(QStringLiteral("contextWindow"), this);
    m_context->setContextObject(this);

    m_screenToFollow = QGuiApplication::primaryScreen();
    if (m_screenToFollow) {
        const QRect geometry = m_screenToFollow->geometry();
        setGeometry(geometry);
        setMinimumSize(geometry.size());
        setMaximumSize(geometry.size());
        setScreen(m_screenToFollow);
    }
}

CaptureWindow::~CaptureWindow()
{
    if (rootObject()) {
        rootObject()->removeEventFilter(this);
    }
}

bool CaptureWindow::loadOverlay()
{
    return loadPage(QStringLiteral("CaptureOverlay.qml"), true, true);
}

bool CaptureWindow::loadDialog()
{
    return loadPage(QStringLiteral("DialogPage.qml"), false, false);
}

bool CaptureWindow::loadViewer()
{
    return loadPage(QStringLiteral("ViewerPage.qml"), false, false);
}

bool CaptureWindow::loadPage(const QString &qmlFile, bool captureEvents, bool annotating)
{
    if (m_engine == nullptr) {
        return false;
    }
    setResizeMode(QQuickView::SizeRootObjectToView);
    setAnnotating(annotating);

    createPrelude();

    m_editor = m_engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SelectionEditor"));
    if (auto *editor = selectionEditor(m_editor)) {
        if (!m_editorConnected) {
            QObject::connect(editor, &spectacle_qt::SelectionEditor::accepted, this,
                             [this](QRectF rect, qint32 actions) {
                                 ++m_acceptedCount;
                                 m_lastAcceptedRect = rect;
                                 m_lastAcceptedActions = actions;
                             });
            m_editorConnected = true;
        }
    }
    configureScreenForEditor();

    const QUrl source(QStringLiteral("qrc:/qt/qml/org/kde/spectacle/private/qml/%1").arg(qmlFile));
    m_component = std::make_unique<QQmlComponent>(m_engine, source, this);
    for (int i = 0; i < 200 && m_component->isLoading(); ++i) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 10);
    }
    if (m_component->isError()) {
        for (const QQmlError &error : m_component->errors()) {
            qWarning() << "OVERLAY_COMPONENT_ERROR" << error.toString();
        }
    }
    QVariantMap initialProperties;
    initialProperties.insert(QStringLiteral("parent"), QVariant::fromValue(contentItem()));
    QObject *object = nullptr;
    if (m_component->isReady()) {
        object = m_component->createWithInitialProperties(initialProperties, m_context);
    }
    if (!object) {
        for (const QQmlError &error : m_component->errors()) {
            qWarning() << "OVERLAY_CREATE_ERROR" << error.toString();
        }
    }
    setContent(source, m_component.get(), object);
    for (int i = 0; i < 200 && status() == QQuickView::Loading; ++i) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 10);
    }
    if (status() != QQuickView::Ready || rootObject() == nullptr) {
        qWarning() << "CAPTURE_WINDOW_LOAD_FAILED file=" << qmlFile << "status=" << int(status());
        for (const QQmlError &error : m_component->errors()) {
            qWarning() << "OVERLAY_LOAD_ERROR" << error.toString();
        }
        return false;
    }
    if (captureEvents) {
        rootObject()->installEventFilter(this);
        rootObject()->setFocus(true);
    }

    const QPalette palette = QGuiApplication::palette();
    if (qmlFile == QStringLiteral("DialogPage.qml")) {
        setColor(palette.color(QPalette::Window));
        const QSize implicitSize{qRound(rootObject()->implicitWidth()),
                                 qRound(rootObject()->implicitHeight())};
        if (implicitSize.width() > 0 && implicitSize.height() > 0) {
            setMinimumSize(implicitSize);
            setMaximumSize(implicitSize);
        }
    } else if (qmlFile == QStringLiteral("ViewerPage.qml")) {
        setColor(palette.color(QPalette::Base));
        const QSize minimumSize{rootObject()->property("minimumWidth").toInt(),
                                rootObject()->property("minimumHeight").toInt()};
        if (minimumSize.width() > 0 && minimumSize.height() > 0) {
            setMinimumSize(minimumSize);
        }
    }
    return true;
}

QQuickItem *CaptureWindow::overlayRoot() const
{
    return rootObject();
}

bool CaptureWindow::isAnnotating() const
{
    return m_annotating;
}

void CaptureWindow::setAnnotating(bool annotating)
{
    if (m_annotating == annotating) {
        return;
    }
    m_annotating = annotating;
    Q_EMIT annotatingChanged();
}

qreal CaptureWindow::logicalX() const
{
    return platformIsX11() ? x() / devicePixelRatio() : qreal(x());
}

qreal CaptureWindow::logicalY() const
{
    return platformIsX11() ? y() / devicePixelRatio() : qreal(y());
}

QScreen *CaptureWindow::screenToFollow() const
{
    return m_screenToFollow;
}

qreal CaptureWindow::maxDevicePixelRatio() const
{
    return devicePixelRatio();
}

QVariantList CaptureWindow::captureWindows() const
{
    QVariantList list;
    list.append(QVariant::fromValue<QObject *>(const_cast<CaptureWindow *>(this)));
    return list;
}

qreal CaptureWindow::dprRound(qreal value) const
{
    const qreal dpr = devicePixelRatio();
    return std::round(value * dpr) / dpr;
}

QPointF CaptureWindow::dprRound(const QPointF &point) const
{
    const qreal dpr = devicePixelRatio();
    return QPointF(std::round(point.x() * dpr) / dpr, std::round(point.y() * dpr) / dpr);
}

qreal CaptureWindow::dprCeil(qreal value) const
{
    const qreal dpr = devicePixelRatio();
    return std::ceil(value * dpr) / dpr;
}

qreal CaptureWindow::dprFloor(qreal value) const
{
    const qreal dpr = devicePixelRatio();
    return std::floor(value * dpr) / dpr;
}

QString CaptureWindow::baseFileName(const QUrl &url) const
{
    return url.fileName();
}

void CaptureWindow::startDrag()
{
    QWindow::startSystemMove();
}

bool CaptureWindow::startSystemMove()
{
    return QWindow::startSystemMove();
}

bool CaptureWindow::accept()
{
    if (auto *editor = selectionEditor(m_editor)) {
        return editor->acceptSelection(0);
    }
    return false;
}

void CaptureWindow::cancel()
{
    close();
}

void CaptureWindow::save()
{
    if (auto *editor = selectionEditor(m_editor)) {
        editor->acceptSelection(1 | 16); // Save | UserAction
    }
}

void CaptureWindow::saveAs()
{
    if (auto *editor = selectionEditor(m_editor)) {
        editor->acceptSelection(2 | 16); // SaveAs | UserAction
    }
}

void CaptureWindow::copyImage()
{
    if (auto *editor = selectionEditor(m_editor)) {
        editor->acceptSelection(4 | 16); // CopyImage | UserAction
    }
}

void CaptureWindow::copyLocation()
{
    if (auto *editor = selectionEditor(m_editor)) {
        editor->acceptSelection(1 | 8 | 16); // Save | CopyPath | UserAction
    }
}

void CaptureWindow::showPreferencesDialog() {}
void CaptureWindow::showColorDialog(int option) { Q_UNUSED(option); }
void CaptureWindow::showPrintDialog() {}

QString CaptureWindow::ensureFakeImage()
{
    const QString path = QDir(QDir::tempPath()).filePath(QStringLiteral("spectacle-qt-f3-fake-640x400.png"));
    const QFileInfo info(path);
    if (!info.exists() || info.size() == 0) {
        QImage image(640, 400, QImage::Format_ARGB32_Premultiplied);
        image.fill(QColor(43, 93, 138));
        QPainter painter(&image);
        painter.fillRect(0, 0, 640, 40, QColor(30, 70, 110));
        painter.fillRect(40, 80, 200, 120, QColor(220, 180, 90));
        painter.fillRect(300, 120, 260, 200, QColor(70, 130, 100));
        painter.end();
        image.save(path, "PNG");
    }
    return path;
}

void CaptureWindow::createPrelude()
{
    const QString imagePath = ensureFakeImage();
    QQmlComponent component(m_engine);
    const QString qml = QStringLiteral(R"QML(
import QtQuick
import org.kde.kquickimageeditor
import org.kde.spectacle.private
QtObject {
    property AnnotationDocument doc: AnnotationDocument {}
    Component.onCompleted: {
        SpectacleCore.annotationDocument = doc
        doc.setBaseImage("%1")
    }
}
)QML")
                            .arg(imagePath);
    component.setData(qml.toUtf8(), QUrl(QStringLiteral("qrc:/spectacle-qt/OverlayPrelude.qml")));
    if (component.isError()) {
        for (const QQmlError &error : component.errors()) {
            qWarning() << "OVERLAY_PRELUDE_ERROR" << error.toString();
        }
        return;
    }
    m_prelude = component.create();
    if (m_prelude) {
        m_prelude->setParent(this);
    } else {
        for (const QQmlError &error : component.errors()) {
            qWarning() << "OVERLAY_PRELUDE_CREATE_ERROR" << error.toString();
        }
    }
}

QRectF CaptureWindow::mapFromPlatformRect(const QRectF &rect, qreal dpr) const
{
    if (rect.isEmpty() || !platformIsX11()) {
        return rect;
    }
    return QRectF(rect.x() / dpr, rect.y() / dpr, rect.width(), rect.height());
}

void CaptureWindow::configureScreenForEditor()
{
    auto *editor = selectionEditor(m_editor);
    if (!editor) {
        return;
    }
    const QScreen *screen = m_screenToFollow ? m_screenToFollow.data() : QGuiApplication::primaryScreen();
    const QRectF platformRect = screen ? QRectF(screen->geometry()) : QRectF(0, 0, width(), height());
    const qreal dpr = screen ? screen->devicePixelRatio() : devicePixelRatio();
    const QRectF logical = mapFromPlatformRect(platformRect, dpr);
    editor->configureScreens(logical.x(), logical.y(), logical.width(), logical.height(), dpr);
    editor->reset();
}

QPointF CaptureWindow::mapSceneToLogicalGlobalPoint(const QPointF &scenePoint) const
{
    const QPointF rounded = dprRound(scenePoint);
    const QPointF windowPos = position();
    if (platformIsX11()) {
        return rounded + windowPos / devicePixelRatio();
    }
    return rounded + windowPos;
}

void CaptureWindow::updateItemCursor(QQuickItem *item)
{
    if (!item) {
        return;
    }
    if (auto *editor = selectionEditor(m_editor)) {
        item->setCursor(static_cast<Qt::CursorShape>(editor->cursorShape()));
    }
}

bool CaptureWindow::eventFilter(QObject *watched, QEvent *event)
{
    auto *item = qobject_cast<QQuickItem *>(watched);
    auto *editor = selectionEditor(m_editor);
    if (!item || !editor) {
        return false;
    }

    switch (event->type()) {
    case QEvent::KeyPress: {
        auto *keyEvent = static_cast<QKeyEvent *>(event);
        const Qt::KeyboardModifiers modifiers = keyEvent->modifiers();
        editor->keyPress(keyEvent->key(),
                         modifiers.testFlag(Qt::ShiftModifier),
                         modifiers.testFlag(Qt::AltModifier));
        switch (keyEvent->key()) {
        case Qt::Key_Return:
        case Qt::Key_Enter:
        case Qt::Key_Up:
        case Qt::Key_Right:
        case Qt::Key_Down:
        case Qt::Key_Left:
            keyEvent->accept();
            break;
        default:
            break;
        }
        break;
    }
    case QEvent::KeyRelease: {
        auto *keyEvent = static_cast<QKeyEvent *>(event);
        editor->keyRelease(keyEvent->key());
        switch (keyEvent->key()) {
        case Qt::Key_Return:
        case Qt::Key_Enter:
        case Qt::Key_Up:
        case Qt::Key_Right:
        case Qt::Key_Down:
        case Qt::Key_Left:
            keyEvent->accept();
            break;
        default:
            break;
        }
        break;
    }
    case QEvent::HoverMove: {
        auto *hoverEvent = static_cast<QHoverEvent *>(event);
        const QPointF pos = mapSceneToLogicalGlobalPoint(hoverEvent->scenePosition());
        editor->hoverMove(pos.x(), pos.y());
        updateItemCursor(item);
        break;
    }
    case QEvent::MouseButtonPress: {
        auto *mouseEvent = static_cast<QMouseEvent *>(event);
        if (mouseEvent->button() & (Qt::LeftButton | Qt::RightButton)) {
            item->setFocus(true);
        }
        const QPointF pos = mapSceneToLogicalGlobalPoint(mouseEvent->scenePosition());
        editor->mousePress(pos.x(),
                           pos.y(),
                           int(mouseEvent->button()),
                           mouseEvent->source() != Qt::MouseEventNotSynthesized);
        updateItemCursor(item);
        mouseEvent->accept();
        break;
    }
    case QEvent::MouseMove: {
        auto *mouseEvent = static_cast<QMouseEvent *>(event);
        const QPointF pos = mapSceneToLogicalGlobalPoint(mouseEvent->scenePosition());
        editor->mouseMove(pos.x(), pos.y());
        updateItemCursor(item);
        mouseEvent->accept();
        break;
    }
    case QEvent::MouseButtonRelease: {
        auto *mouseEvent = static_cast<QMouseEvent *>(event);
        editor->mouseRelease(int(mouseEvent->button()));
        updateItemCursor(item);
        mouseEvent->accept();
        break;
    }
    case QEvent::MouseButtonDblClick: {
        auto *mouseEvent = static_cast<QMouseEvent *>(event);
        const QPointF pos = mapSceneToLogicalGlobalPoint(mouseEvent->scenePosition());
        // The double click handler uses the last mouse position; update it first.
        editor->hoverMove(pos.x(), pos.y());
        editor->mouseDoubleClick(int(mouseEvent->button()));
        updateItemCursor(item);
        mouseEvent->accept();
        break;
    }
    default:
        break;
    }
    return false;
}

void CaptureWindow::sendMousePress(const QPointF &pos, Qt::MouseButton button, bool synthesized)
{
    if (!rootObject()) {
        return;
    }
    const Qt::MouseButtons buttons = button;
    const Qt::MouseEventSource source = synthesized ? Qt::MouseEventSynthesizedByApplication
                                                     : Qt::MouseEventNotSynthesized;
    QMouseEvent event(QEvent::MouseButtonPress, pos, pos, pos, button, buttons, Qt::NoModifier, source);
    QCoreApplication::sendEvent(rootObject(), &event);
}

void CaptureWindow::sendMouseMove(const QPointF &pos, Qt::MouseButtons buttons)
{
    if (!rootObject()) {
        return;
    }
    QMouseEvent event(QEvent::MouseMove, pos, pos, pos, Qt::NoButton, buttons, Qt::NoModifier,
                      Qt::MouseEventNotSynthesized);
    QCoreApplication::sendEvent(rootObject(), &event);
}

void CaptureWindow::sendMouseRelease(const QPointF &pos, Qt::MouseButton button)
{
    if (!rootObject()) {
        return;
    }
    QMouseEvent event(QEvent::MouseButtonRelease, pos, pos, pos, button, Qt::NoButton, Qt::NoModifier,
                      Qt::MouseEventNotSynthesized);
    QCoreApplication::sendEvent(rootObject(), &event);
}

void CaptureWindow::sendMouseDoubleClick(const QPointF &pos, Qt::MouseButton button)
{
    if (!rootObject()) {
        return;
    }
    QMouseEvent event(QEvent::MouseButtonDblClick, pos, pos, pos, button, button, Qt::NoModifier,
                      Qt::MouseEventNotSynthesized);
    QCoreApplication::sendEvent(rootObject(), &event);
}

void CaptureWindow::sendHoverMove(const QPointF &pos)
{
    if (!rootObject()) {
        return;
    }
    QHoverEvent event(QEvent::HoverMove, pos, pos, pos);
    QCoreApplication::sendEvent(rootObject(), &event);
}

void CaptureWindow::sendKeyPress(int key, Qt::KeyboardModifiers modifiers)
{
    if (!rootObject()) {
        return;
    }
    QKeyEvent event(QEvent::KeyPress, key, modifiers);
    QCoreApplication::sendEvent(rootObject(), &event);
}

void CaptureWindow::sendKeyRelease(int key, Qt::KeyboardModifiers modifiers)
{
    if (!rootObject()) {
        return;
    }
    QKeyEvent event(QEvent::KeyRelease, key, modifiers);
    QCoreApplication::sendEvent(rootObject(), &event);
}
