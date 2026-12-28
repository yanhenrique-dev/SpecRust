#include "spectacle-qt/src/qt_ffi.cxx.h"
#include "capture_window.h"

#include <QApplication>
#include <QColor>
#include <QCoreApplication>
#include <QDir>
#include <QEvent>
#include <QExposeEvent>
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
#include <QComboBox>
#include <QDesktopServices>
#include <QDialog>
#include <QDialogButtonBox>
#include <QLabel>
#include <QLocale>
#include <QMessageBox>
#include <QSettings>
#include <QStandardPaths>
#include <QVBoxLayout>
#include <QWhatsThis>
#include <QWindow>
#include <QCursor>
#include <QScreen>
#include <QQuickItem>
#include <QQmlComponent>
#include <QResizeEvent>
#include <QStyleHints>
#include <QVariant>
#include <algorithm>
#include <cmath>

#include "spectacle-qt/src/overlay.cxxqt.h"
#include "spectacle-qt/src/selection.cxxqt.h"
#include "annotation_shim.h"
#include "core_factory.h"
#include "export_shim.h"
#include "menu_shim.h"

#ifdef SPECTACLE_QT_KF6_I18N
#include <KLocalizedQmlContext>
#include <KLocalizedString>
#endif
#ifdef SPECTACLE_QT_KF6_WINDOWSYSTEM
#include <KWaylandExtras>
#endif
#ifdef SPECTACLE_QT_LAYERSHELLQT
#include <LayerShellQt/Window>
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

QObject *exportManagerFor(QQmlEngine *engine)
{
    if (!engine) {
        return nullptr;
    }
    return engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ExportManager"));
}

bool invokeExport(QObject *manager, int actions, const QString &url = QString())
{
    if (!manager) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(
        manager,
        "exportImage",
        Qt::DirectConnection,
        Q_RETURN_ARG(bool, result),
        Q_ARG(int, actions),
        Q_ARG(QString, url));
    return invoked && result;
}

QObject *spectacleCoreFor(QQmlEngine *engine)
{
    if (!engine) {
        return nullptr;
    }
    return engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
}

bool coreVideoMode(QQmlEngine *engine)
{
    QObject *core = spectacleCoreFor(engine);
    return core && core->property("videoMode").toBool();
}

QString coreCurrentVideo(QQmlEngine *engine)
{
    QObject *core = spectacleCoreFor(engine);
    return core ? core->property("currentVideo").toUrl().toString() : QString();
}

bool invokeExportVideo(QObject *manager, int actions, const QString &input)
{
    if (!manager) {
        return false;
    }
    bool result = false;
    const bool invoked = QMetaObject::invokeMethod(
        manager,
        "exportVideo",
        Qt::DirectConnection,
        Q_RETURN_ARG(bool, result),
        Q_ARG(int, actions),
        Q_ARG(QString, input),
        Q_ARG(QString, QString()));
    return invoked && result;
}

QQmlEngine *sharedQmlEngine()
{
    static QPointer<QQmlEngine> shared;
    if (!shared) {
        shared = new QQmlEngine(QCoreApplication::instance());
#ifdef SPECTACLE_QT_KF6_I18N
        static const bool i18nDomainSet = [] {
            KLocalizedString::setApplicationDomain(QByteArrayLiteral("spectacle"));
            const QByteArray localeDir = qgetenv("SPECTACLE_LOCALE_DIR");
            if (!localeDir.isEmpty()) {
                const QList<QByteArray> dirs = localeDir.split(':');
                for (const QByteArray &dir : dirs) {
                    if (!dir.isEmpty()) {
                        KLocalizedString::addDomainLocaleDir(
                            QByteArrayLiteral("spectacle"), QString::fromLocal8Bit(dir));
                    }
                }
            }
            const QString appLocale = QCoreApplication::applicationDirPath()
                + QStringLiteral("/../share/locale");
            if (QDir(appLocale).exists()) {
                KLocalizedString::addDomainLocaleDir(QByteArrayLiteral("spectacle"), appLocale);
            }
            return true;
        }();
        Q_UNUSED(i18nDomainSet);
        auto *i18nContext = new KLocalizedQmlContext(shared);
        shared->rootContext()->setContextObject(i18nContext);
        QQmlEngine::setContextForObject(i18nContext, shared->rootContext());
#else
        shared->rootContext()->setContextObject(new I18nContext(shared));
#endif
    }
    return shared;
}
}

QList<CaptureWindow *> CaptureWindow::s_captureWindows = {};
QList<CaptureWindow *> CaptureWindow::s_windows = {};
qreal CaptureWindow::s_maxDevicePixelRatio = 1;
bool CaptureWindow::s_synchronizingVisibility = false;
bool CaptureWindow::s_synchronizingTitle = false;
bool CaptureWindow::s_resetPending = false;
QByteArray CaptureWindow::s_activationToken;
QByteArray CaptureWindow::s_lastAppliedActivationToken;
CaptureWindow::TitlePreset CaptureWindow::s_lastTitlePreset = CaptureWindow::Default;
QString CaptureWindow::s_previousTitle;
QString CaptureWindow::s_lastXdgToplevelTag;

CaptureWindow::CaptureWindow(QWindow *parent)
    : CaptureWindow(QGuiApplication::primaryScreen(), parent)
{
}

CaptureWindow::CaptureWindow(QScreen *screen, QWindow *parent)
    : QQuickView(sharedQmlEngine(), parent)
    , m_screenToFollow(screen ? screen : QGuiApplication::primaryScreen())
{
    setFlags(Qt::Window);
    setColor(Qt::transparent);
    setTextRenderType(QQuickWindow::NativeTextRendering);
    s_windows.append(this);

    // Atalhos como em CaptureWindow/ViewerWindow do C++.
    new QShortcut(QKeySequence::Save, this, this, &CaptureWindow::save);
    new QShortcut(QKeySequence::SaveAs, this, this, &CaptureWindow::saveAs);
    new QShortcut(QKeySequence::Copy, this, this, &CaptureWindow::copyImage);
    new QShortcut(QKeySequence::Print, this, this, &CaptureWindow::showPrintDialog);

    m_engine = qobject_cast<QQmlEngine *>(engine());
    m_context = new QQmlContext(m_engine->rootContext(), this);
    m_context->setContextProperty(QStringLiteral("contextWindow"), this);
    m_context->setContextObject(this);

    if (m_screenToFollow) {
        connect(m_screenToFollow, &QScreen::geometryChanged, this, &CaptureWindow::syncGeometryWithScreen);
        connect(m_screenToFollow, &QScreen::physicalDotsPerInchChanged, this, &CaptureWindow::syncGeometryWithScreen);
        setScreen(m_screenToFollow);
    }
    connect(this, &QWindow::screenChanged, this, [this] {
        if (m_mode == Overlay) {
            syncGeometryWithScreen();
        }
    });

    // Sincroniza visibilidade entre as CaptureWindows da mesma captura,
    // como no construtor de CaptureWindow.cpp.
    connect(this, &QWindow::visibilityChanged, this, [this](QWindow::Visibility visibility) {
        if (m_mode != Overlay || s_synchronizingVisibility || s_captureWindows.size() <= 1) {
            return;
        }
        s_synchronizingVisibility = true;
        const auto windows = s_captureWindows;
        for (CaptureWindow *window : windows) {
            if (window != this) {
                window->setVisibility(visibility);
            }
        }
        s_synchronizingVisibility = false;
    });

    connect(qGuiApp, &QGuiApplication::screenRemoved, this, &CaptureWindow::handleScreenRemoved);
    connect(this, &QWindow::xChanged, this, &CaptureWindow::logicalXChanged);
    connect(this, &QWindow::yChanged, this, &CaptureWindow::logicalYChanged);
}

CaptureWindow::~CaptureWindow()
{
    unregisterCaptureWindow();
    s_windows.removeOne(this);
    if (rootObject()) {
        rootObject()->removeEventFilter(this);
    }
}

QList<CaptureWindow *> CaptureWindow::instances()
{
    return s_windows;
}

void CaptureWindow::registerCaptureWindow()
{
    if (!m_registered) {
        s_captureWindows.append(this);
        m_registered = true;
    }
}

void CaptureWindow::unregisterCaptureWindow()
{
    if (m_registered) {
        s_captureWindows.removeOne(this);
        m_registered = false;
    }
    s_windows.removeOne(this);
}

void CaptureWindow::handleScreenRemoved(QScreen *screen)
{
    if (m_mode != Overlay || !screen || m_screenToFollow != screen) {
        return;
    }
    unregisterCaptureWindow();
    close();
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

bool CaptureWindow::loadViewerExisting()
{
    return loadPage(QStringLiteral("ViewerPage.qml"), false, false, false);
}

bool CaptureWindow::loadPage(const QString &qmlFile, bool captureEvents, bool annotating, bool resetCapture)
{
    if (m_engine == nullptr) {
        return false;
    }
    setResizeMode(QQuickView::SizeRootObjectToView);
    setAnnotating(annotating);

    if (qmlFile == QStringLiteral("CaptureOverlay.qml")) {
        m_mode = Overlay;
        Qt::WindowFlags windowFlags = Qt::Window | Qt::FramelessWindowHint | Qt::NoDropShadowWindowHint;
#if QT_VERSION >= QT_VERSION_CHECK(6, 12, 0)
        windowFlags |= Qt::ExpandedClientAreaHint;
#else
        windowFlags |= Qt::MaximizeUsingFullscreenGeometryHint;
#endif
        setFlags(windowFlags);
        setWindowStates(Qt::WindowFullScreen);
        setColor(Qt::transparent);
        s_lastXdgToplevelTag = QStringLiteral("region-editor");
#ifdef SPECTACLE_QT_KF6_WINDOWSYSTEM
        KWaylandExtras::setXdgToplevelTag(this, s_lastXdgToplevelTag);
#endif
        syncGeometryWithScreen();
        registerCaptureWindow();
        s_resetPending = true;
        const QString overlayTitle = titlePresetString(TitlePreset::Unsaved);
        for (CaptureWindow *window : s_captureWindows) {
            if (window->m_mode == Overlay) {
                window->setTitle(overlayTitle);
            }
        }
    } else if (qmlFile == QStringLiteral("DialogPage.qml")) {
        m_mode = Dialog;
        setFlags(Qt::Window);
        setBackgroundColorRole(QPalette::Window);
        setTitle(titlePresetString(TitlePreset::Default));
    } else if (qmlFile == QStringLiteral("ViewerPage.qml")) {
        m_mode = Viewer;
        setFlags(Qt::Window);
        setBackgroundColorRole(QPalette::Base);
    }

    createPrelude();

    m_editor = m_engine->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SelectionEditor"));
    if (auto *editor = selectionEditor(m_editor)) {
        spectacle_qt_register_selection_editor(reinterpret_cast<std::size_t>(m_editor));
        if (!m_editorConnected) {
            QObject::connect(editor, &spectacle_qt::SelectionEditor::accepted, this,
                             [this](QRectF rect, qint32 actions) {
                                 ++m_acceptedCount;
                                 m_lastAcceptedRect = rect;
                                 m_lastAcceptedActions = actions;
                                 spectacle_qt_core_handle_selection_accepted(
                                     rect.x(), rect.y(), rect.width(), rect.height(), actions);
                             });
            m_editorConnected = true;
        }
    }
    if (m_mode == Overlay) {
        configureScreenForEditor();
    }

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
    spectacle_qt_ensure_icon_theme();

    if (m_mode == Dialog) {
        updateColor();
        const QSize implicitSize{qRound(rootObject()->implicitWidth()),
                                 qRound(rootObject()->implicitHeight())};
        if (implicitSize.width() > 0 && implicitSize.height() > 0) {
            setMinimumSize(implicitSize);
            setMaximumSize(implicitSize);
        }
        connect(rootObject(), &QQuickItem::implicitWidthChanged, this, [this]() {
            if (rootObject()) {
                const int implicitWidth = qRound(rootObject()->implicitWidth());
                setMinimumWidth(implicitWidth);
                setMaximumWidth(implicitWidth);
            }
        });
        connect(rootObject(), &QQuickItem::implicitHeightChanged, this, [this]() {
            if (rootObject()) {
                const int implicitHeight = qRound(rootObject()->implicitHeight());
                setMinimumHeight(implicitHeight);
                setMaximumHeight(implicitHeight);
            }
        });
    } else if (m_mode == Viewer) {
        updateColor();
        updateMinimumSize();
        connect(rootObject(), SIGNAL(minimumWidthChanged()), this, SLOT(updateMinimumSize()));
        connect(rootObject(), SIGNAL(minimumHeightChanged()), this, SLOT(updateMinimumSize()));
        int savedWidth = 0;
        int savedHeight = 0;
        const QSize screenSize = viewerScreenSize();
        if (spectacle_qt_viewer_window_size(screenSize.width(), screenSize.height(),
                                            savedWidth, savedHeight)) {
            resize(savedWidth, savedHeight);
        }
    }
    if ((m_mode == Dialog || m_mode == Viewer) && rootObject()) {
        // Viewer/Diálogo alimentados pelo AnnotationDocument renderizado
        // (AnnotationBridge F6); fallback para a imagem fake se o KQuickImageEditor
        // não estiver disponível no build. No fluxo OCR (loadViewerExisting)
        // preserva a captura/anotação atual já recortada.
        QObject *manager = exportManagerFor(m_engine);
        if (resetCapture
            && !spectacle_qt_annotation_new_capture_from_file(ensureFakeImage())
            && manager) {
            QMetaObject::invokeMethod(manager,
                                      "setImageFromFile",
                                      Qt::DirectConnection,
                                      Q_ARG(QString, ensureFakeImage()));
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
    return s_maxDevicePixelRatio;
}

QVariantList CaptureWindow::captureWindows() const
{
    QVariantList list;
    for (CaptureWindow *window : s_captureWindows) {
        list.append(QVariant::fromValue<QObject *>(window));
    }
    return list;
}

QRectF CaptureWindow::logicalScreenGeometry(const QScreen *screen)
{
    if (!screen) {
        return QRectF();
    }
    QRectF logical = QRectF(screen->geometry());
    const QString qpa = QGuiApplication::platformName();
    const bool platformWayland = qpa.contains(QStringLiteral("wayland"))
        || qpa.contains(QStringLiteral("offscreen")) || qpa.contains(QStringLiteral("minimal"));
    const qreal dpr = screen->devicePixelRatio();
    if (!platformWayland && !logical.isEmpty() && dpr > 0.0) {
        logical = QRectF(logical.x() / dpr, logical.y() / dpr, logical.width(), logical.height());
    }
    return logical;
}

namespace {
QList<QPointer<CaptureWindow>> g_delayWindows;
QList<Qt::WindowStates> g_delayWindowStates;
}

int CaptureWindow::beginCaptureDelay()
{
    g_delayWindows.clear();
    g_delayWindowStates.clear();
    const auto windows = s_windows;
    for (CaptureWindow *window : windows) {
        if (!window || !window->isVisible()) {
            continue;
        }
        g_delayWindows.append(window);
        g_delayWindowStates.append(window->windowStates());
        window->setWindowStates(window->windowStates() | Qt::WindowMinimized);
        window->hide();
    }
    return g_delayWindows.size();
}

void CaptureWindow::hideCaptureDelayWindows()
{
    for (const QPointer<CaptureWindow> &window : g_delayWindows) {
        if (window) {
            window->hide();
        }
    }
}

void CaptureWindow::restoreCaptureDelayWindows()
{
    for (int i = 0; i < g_delayWindows.size(); ++i) {
        CaptureWindow *window = g_delayWindows.at(i).data();
        if (!window) {
            continue;
        }
        if (i < g_delayWindowStates.size()) {
            window->setWindowStates(g_delayWindowStates.at(i));
        }
        window->show();
        window->raise();
    }
    g_delayWindows.clear();
    g_delayWindowStates.clear();
}

bool CaptureWindow::hasVisibleViewerWindow()
{
    for (CaptureWindow *window : s_windows) {
        if (window && window->mode() == Viewer && window->isVisible()) {
            return true;
        }
    }
    return false;
}

QList<int> CaptureWindow::screenIndexesForCapture(const QList<QRectF> &logicalScreens,
                                                  const QRectF &imageLogicalRect,
                                                  bool videoMode)
{
    QList<int> indexes;
    for (int i = 0; i < logicalScreens.size(); ++i) {
        if (videoMode || imageLogicalRect.isNull() || imageLogicalRect.isEmpty()
            || logicalScreens.at(i).intersects(imageLogicalRect)) {
            indexes.append(i);
        }
    }
    return indexes;
}

int CaptureWindow::prepareRecordingOverlays()
{
    QList<CaptureWindow *> overlays;
    for (CaptureWindow *window : s_captureWindows) {
        if (window && window->mode() == Overlay) {
            overlays.append(window);
        }
    }
    if (overlays.isEmpty()) {
        return 0;
    }
    setVisibilityForAll(QWindow::Hidden);
    for (CaptureWindow *window : overlays) {
        window->prepareRecordingOverlay();
    }
    setVisibilityForAll(QWindow::FullScreen);
    for (CaptureWindow *window : overlays) {
        window->raise();
    }
    return overlays.size();
}

QString CaptureWindow::lastXdgToplevelTag()
{
    return s_lastXdgToplevelTag;
}

void CaptureWindow::prepareRecordingOverlay()
{
    if (m_mode != Overlay) {
        return;
    }
    m_recordingOverlay = true;
    m_recordingOverlayCloseOnDismissed = true;
    // LayerShellQt::Window::LayerOverlay == 3
    m_recordingOverlayLayer = 3;
    // AnchorTop|AnchorBottom|AnchorLeft|AnchorRight == 1|2|4|8
    m_recordingOverlayAnchors = 1 | 2 | 4 | 8;
    m_recordingOverlayExclusiveZone = -1;
    // KeyboardInteractivityNone == 0
    m_recordingOverlayKeyboardInteractivity = 0;

    // Necessário antes de recriar a QPlatformWindow no Wayland.
    destroy();
    setFlag(Qt::WindowTransparentForInput, true);
    setFlag(Qt::WindowStaysOnTopHint, true);
#ifdef SPECTACLE_QT_LAYERSHELLQT
    if (auto *layerWindow = LayerShellQt::Window::get(this)) {
        layerWindow->setCloseOnDismissed(m_recordingOverlayCloseOnDismissed);
        layerWindow->setLayer(LayerShellQt::Window::LayerOverlay);
        layerWindow->setAnchors(LayerShellQt::Window::Anchors(
            LayerShellQt::Window::AnchorTop | LayerShellQt::Window::AnchorBottom
            | LayerShellQt::Window::AnchorLeft | LayerShellQt::Window::AnchorRight));
        layerWindow->setExclusiveZone(m_recordingOverlayExclusiveZone);
        layerWindow->setKeyboardInteractivity(
            LayerShellQt::Window::KeyboardInteractivityNone);
        layerWindow->setScreen(m_screenToFollow.data());
    }
#endif
    setWindowStates(Qt::WindowFullScreen);
}

QString CaptureWindow::titlePresetString(TitlePreset preset, const QString &fileName)
{
    if (preset == TitlePreset::Timer) {
        int remaining = 0;
        QQmlEngine *engine = !s_windows.isEmpty()
            ? s_windows.constFirst()->m_engine
            : spectacle_qt_shared_qml_engine();
        if (engine) {
            if (auto *core = engine->singletonInstance<QObject *>(
                    QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"))) {
                remaining = core->property("captureTimeRemaining").toInt();
            }
        }
        const int seconds = static_cast<int>(std::ceil(remaining / 1000.0));
        return spectacle_qt_i18n_text_plural(QStringLiteral("@title:window"),
                                            QStringLiteral("%1 second"),
                                            QStringLiteral("%1 seconds"),
                                            seconds);
    } else if (preset == TitlePreset::Unsaved) {
        return spectacle_qt_i18n_text(
                   QStringLiteral("@title:window Unsaved Screenshot"), QStringLiteral("Unsaved"))
            + QStringLiteral("*");
    } else if (preset == TitlePreset::Saved && !fileName.isEmpty()) {
        return fileName;
    } else if (preset == TitlePreset::Modified && !fileName.isEmpty()) {
        return fileName + QStringLiteral("*");
    } else if (preset == TitlePreset::Previous && !s_previousTitle.isEmpty()) {
        return s_previousTitle;
    }
    const QString displayName = QGuiApplication::applicationDisplayName();
    if (!displayName.isEmpty()) {
        return displayName;
    }
    return QCoreApplication::applicationName();
}

void CaptureWindow::setTitleForAll(TitlePreset preset, const QString &fileName)
{
    if (s_synchronizingTitle || s_windows.isEmpty()) {
        return;
    }
    s_synchronizingTitle = true;
    const QString newTitle = titlePresetString(preset, fileName);
    if (!newTitle.isEmpty()) {
        if (s_lastTitlePreset != TitlePreset::Timer && s_lastTitlePreset != preset) {
            CaptureWindow *source = nullptr;
            for (CaptureWindow *window : s_windows) {
                if (window->isVisible()) {
                    source = window;
                    break;
                }
            }
            if (!source) {
                source = s_windows.constFirst();
            }
            s_previousTitle = source->title();
        }
        s_lastTitlePreset = preset;
        const auto windows = s_windows;
        for (CaptureWindow *window : windows) {
            window->setTitle(newTitle);
        }
    }
    s_synchronizingTitle = false;
}

void CaptureWindow::setActivationToken(const QByteArray &token)
{
    if (!token.isEmpty()) {
        s_activationToken = token;
    }
}

bool CaptureWindow::hasActivationToken()
{
    return !s_activationToken.isEmpty();
}

QByteArray CaptureWindow::lastAppliedActivationToken()
{
    return s_lastAppliedActivationToken;
}

void CaptureWindow::setVisibilityForAll(QWindow::Visibility visibility)
{
    if (s_synchronizingVisibility || s_captureWindows.isEmpty()) {
        return;
    }
    s_synchronizingVisibility = true;
    const bool visible = visibility != QWindow::Visibility::Hidden
        && visibility != QWindow::Visibility::Minimized;
    const QByteArray token = s_activationToken;
    if (visible && !token.isEmpty()) {
        s_activationToken.clear();
    }
    const auto windows = s_captureWindows;
    for (CaptureWindow *window : windows) {
        if (visible && !token.isEmpty()) {
            qputenv("XDG_ACTIVATION_TOKEN", token);
            s_lastAppliedActivationToken = token;
        }
        if (visibility == QWindow::Visibility::FullScreen) {
            window->setWindowStates(Qt::WindowState::WindowFullScreen);
            window->setVisible(true);
        } else {
            window->setVisibility(visibility);
        }
    }
    if (visible && !token.isEmpty()) {
        qunsetenv("XDG_ACTIVATION_TOKEN");
    }
    s_synchronizingVisibility = false;
}

void CaptureWindow::closeAll()
{
    const auto windows = s_windows;
    for (int i = windows.count() - 1; i >= 0; --i) {
        windows[i]->close();
    }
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
    if (m_mode == Dialog) {
        return;
    }
    bool videoMode = false;
    QString url;
    QVariant image;
    if (m_engine) {
        if (QObject *core = m_engine->singletonInstance<QObject *>(
                QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"))) {
            videoMode = core->property("videoMode").toBool();
            if (videoMode) {
                url = core->property("currentVideo").toUrl().toString();
            }
        }
    }
    if (!videoMode) {
        spectacle_qt_annotation_sync_now();
        if (QObject *manager = exportManagerFor(m_engine)) {
            QMetaObject::invokeMethod(manager, "tempSave", Qt::DirectConnection,
                                      Q_RETURN_ARG(QString, url));
            QMetaObject::invokeMethod(manager, "dragImage", Qt::DirectConnection,
                                      Q_RETURN_ARG(QVariant, image));
        }
    }
    if (url.isEmpty()) {
        return;
    }
    spectacle_qt_export_start_drag(reinterpret_cast<std::size_t>(this), image, videoMode, url);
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
    if (m_mode == Overlay) {
        if (auto *editor = selectionEditor(m_editor)) {
            editor->acceptSelection(1 | 16); // Save | UserAction
        }
        return;
    }
    if (coreVideoMode(m_engine)) {
        return; // vídeo é salvo automaticamente; SaveAction fica desabilitado
    }
    spectacle_qt_annotation_sync_now();
    invokeExport(exportManagerFor(m_engine), 1 | 16); // Save | UserAction
}

void CaptureWindow::saveAs()
{
    if (m_mode == Overlay) {
        if (auto *editor = selectionEditor(m_editor)) {
            editor->acceptSelection(2 | 16); // SaveAs | UserAction
        }
        return;
    }
    if (coreVideoMode(m_engine)) {
        invokeExportVideo(exportManagerFor(m_engine), 2 | 16, coreCurrentVideo(m_engine));
        return;
    }
    spectacle_qt_annotation_sync_now();
    invokeExport(exportManagerFor(m_engine), 2 | 16); // SaveAs | UserAction
}

void CaptureWindow::copyImage()
{
    if (m_mode == Overlay) {
        if (auto *editor = selectionEditor(m_editor)) {
            editor->acceptSelection(4 | 16); // CopyImage | UserAction
        }
        return;
    }
    if (coreVideoMode(m_engine)) {
        return;
    }
    spectacle_qt_annotation_sync_now();
    invokeExport(exportManagerFor(m_engine), 4 | 16); // CopyImage | UserAction
}

void CaptureWindow::copyLocation()
{
    if (m_mode == Overlay) {
        if (auto *editor = selectionEditor(m_editor)) {
            editor->acceptSelection(1 | 8 | 16); // Save | CopyPath | UserAction
        }
        return;
    }
    if (coreVideoMode(m_engine)) {
        invokeExportVideo(exportManagerFor(m_engine), 8 | 16, coreCurrentVideo(m_engine));
        return;
    }
    spectacle_qt_annotation_sync_now();
    invokeExport(exportManagerFor(m_engine), 8 | 16); // CopyPath | UserAction
}

void spectacle_qt_show_preferences_dialog()
{
    static QPointer<QQuickView> preferencesView;
    if (preferencesView) {
        preferencesView->show();
        preferencesView->raise();
        preferencesView->requestActivate();
        return;
    }
    QQmlEngine *engine = sharedQmlEngine();
    auto *view = new QQuickView(engine, nullptr);
    view->setResizeMode(QQuickView::SizeRootObjectToView);
    view->setTitle(spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("Configure Spectacle")));
    view->setColor(QGuiApplication::palette().color(QPalette::Window));
    view->setSource(QUrl(QStringLiteral(
        "qrc:/qt/qml/org/kde/spectacle/private/qml/SettingsDialog.qml")));
    for (int i = 0; i < 200 && view->status() == QQuickView::Loading; ++i) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 10);
    }
    if (view->status() != QQuickView::Ready || !view->rootObject()) {
        for (const QQmlError &error : view->errors()) {
            qWarning() << "SETTINGS_DIALOG_LOAD_ERROR" << error.toString();
        }
        delete view;
        return;
    }
    QObject *root = view->rootObject();
    QObject::connect(root, SIGNAL(closeRequested()), view, SLOT(close()));
    QObject::connect(view, &QWindow::visibleChanged, view, [view](bool visible) {
        if (!visible) {
            view->deleteLater();
        }
    });
    QWindow *activeWindow = QGuiApplication::focusWindow();
    if (!activeWindow) {
        if (auto *widget = QApplication::activeWindow()) {
            activeWindow = widget->windowHandle();
        }
    }
    if (activeWindow && activeWindow->flags().testFlag(Qt::WindowStaysOnTopHint)) {
        view->setFlag(Qt::WindowStaysOnTopHint, true);
    }
    int width = 800;
    int height = 620;
    QScreen *screen = QGuiApplication::screenAt(QCursor::pos());
    if (!screen) {
        screen = QGuiApplication::primaryScreen();
    }
    if (screen) {
        const QRect available = screen->availableGeometry();
        width = std::min(width, available.width());
        height = std::min(height, available.height());
    }
    view->resize(width, height);
    preferencesView = view;
    view->show();
}

namespace {
QWindow *helpAnchorWindow()
{
    if (QWindow *anchor = spectacle_qt_menu_anchor_window()) {
        if (anchor->isVisible()) {
            return anchor;
        }
    }
    if (QWindow *focus = QGuiApplication::focusWindow()) {
        if (focus->isVisible()) {
            return focus;
        }
    }
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *window : windows) {
        if (!window || !window->isVisible()) {
            continue;
        }
        if (window->type() == Qt::Popup || window->type() == Qt::ToolTip) {
            continue;
        }
        return window;
    }
    return nullptr;
}

void presentHelpDialog(QWidget *dialog, QWindow *anchor)
{
    if (!dialog) {
        return;
    }
    const bool topmost = anchor
        && (anchor->visibility() == QWindow::FullScreen
            || anchor->flags().testFlag(Qt::WindowStaysOnTopHint));
    if (topmost) {
        dialog->setWindowFlag(Qt::WindowStaysOnTopHint, true);
    }
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->winId();
    if (anchor && dialog->windowHandle()) {
        dialog->windowHandle()->setTransientParent(anchor);
    }
    dialog->show();
    if (dialog->windowHandle()) {
        dialog->windowHandle()->requestActivate();
    }
    dialog->raise();
}

void showSwitchLanguageDialog(QWindow *anchor)
{
    auto *dialog = new QDialog(nullptr);
    dialog->setObjectName(QStringLiteral("spectacleSwitchLanguageDialog"));
    dialog->setWindowTitle(spectacle_qt_i18n_text(
        QStringLiteral(""), QStringLiteral("Switch Application Language")));
    auto *layout = new QVBoxLayout(dialog);
    auto *label = new QLabel(
        spectacle_qt_i18n_text(
            QStringLiteral(""),
            QStringLiteral("Please choose the language which should be used for this application:")),
        dialog);
    label->setWordWrap(true);
    layout->addWidget(label);
    auto *combo = new QComboBox(dialog);
    combo->setObjectName(QStringLiteral("spectacleLanguageCombo"));
    struct LanguageEntry {
        QString code;
        QString label;
    };
    QList<LanguageEntry> languages;
    QStringList seen;
    const auto addLanguage = [&languages, &seen](const QString &code) {
        if (code.isEmpty() || seen.contains(code)) {
            return;
        }
        seen.append(code);
        QLocale locale(code);
        QString native = locale.nativeLanguageName();
        if (native.isEmpty()) {
            native = code;
        }
        languages.append({code, QStringLiteral("%1 (%2)").arg(native, code)});
    };
    addLanguage(QStringLiteral("en"));
    const QStringList roots = QStandardPaths::standardLocations(QStandardPaths::GenericDataLocation);
    for (const QString &root : roots) {
        const QDir localeDir(root + QStringLiteral("/locale"));
        if (!localeDir.exists()) {
            continue;
        }
        const QStringList codes =
            localeDir.entryList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name);
        for (const QString &code : codes) {
            if (QFileInfo::exists(localeDir.filePath(
                    code + QStringLiteral("/LC_MESSAGES/spectacle.mo")))) {
                addLanguage(code);
            }
        }
    }
    std::sort(languages.begin(), languages.end(),
              [](const LanguageEntry &a, const LanguageEntry &b) {
                  return a.label.localeAwareCompare(b.label) < 0;
              });
    for (const LanguageEntry &entry : languages) {
        combo->addItem(entry.label, entry.code);
    }
    const int currentIndex = combo->findData(QLocale().name());
    if (currentIndex >= 0) {
        combo->setCurrentIndex(currentIndex);
    }
    layout->addWidget(combo);
    auto *buttons =
        new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, dialog);
    layout->addWidget(buttons);
    QObject::connect(buttons, &QDialogButtonBox::accepted, dialog, [dialog, combo]() {
        const QString code = combo->currentData().toString();
        spectacle_qt_i18n_apply_language(code);
        if (QQmlEngine *engine = spectacle_qt_shared_qml_engine()) {
            engine->retranslate();
        }
        const QString configHome =
            QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
        if (!configHome.isEmpty()) {
            QSettings settings(configHome + QStringLiteral("/kdeglobals"),
                               QSettings::IniFormat);
            settings.setValue(QStringLiteral("General/Language"), code);
            settings.sync();
        }
        qInfo().noquote() << "HELP_MENU_ACTION kind=4 applied_language=" << code;
        dialog->accept();
    });
    QObject::connect(buttons, &QDialogButtonBox::rejected, dialog, &QDialog::reject);
    presentHelpDialog(dialog, anchor);
    qInfo().noquote() << "HELP_MENU_ACTION kind=4 dialog=switch_language languages="
                      << languages.size();
}

void showAboutSpectacleDialog(QWindow *anchor)
{
    auto *box = new QMessageBox(
        QMessageBox::Information,
        spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("About Spectacle")),
        spectacle_qt_i18n_text(
            QStringLiteral(""),
            QStringLiteral("Spectacle 2.1.0 (base Spectacle 6.8.80)\n"
                           "KDE Screenshot Utility\n\n"
                           "Authors:\n"
                           "    Boudhayan Gupta <bgupta@kde.org>\n"
                           "    David Redondo <kde@david-redondo.de>\n"
                           "    Noah Davis <noahadvs@gmail.com>\n\n"
                           "License: GPL v2")),
        QMessageBox::Ok,
        nullptr);
    box->setObjectName(QStringLiteral("spectacleAboutSpectacleDialog"));
    presentHelpDialog(box, anchor);
    qInfo().noquote() << "HELP_MENU_ACTION kind=5 dialog=about_spectacle";
}

void showAboutKdeDialog(QWindow *anchor)
{
    auto *box = new QMessageBox(
        QMessageBox::Information,
        spectacle_qt_i18n_text(QStringLiteral(""), QStringLiteral("About KDE")),
        spectacle_qt_i18n_text(
            QStringLiteral(""),
            QStringLiteral("KDE is a world-wide community of software engineers, artists, "
                           "writers, translators and creators.\n\n"
                           "https://www.kde.org/")),
        QMessageBox::Ok,
        nullptr);
    box->setObjectName(QStringLiteral("spectacleAboutKdeDialog"));
    presentHelpDialog(box, anchor);
    qInfo().noquote() << "HELP_MENU_ACTION kind=6 dialog=about_kde";
}
} // namespace

void spectacle_qt_show_help_action(int kind)
{
    QWindow *anchor = helpAnchorWindow();
    switch (kind) {
    case 1: {
        const QUrl url(QStringLiteral(
            "https://docs.kde.org/stable5/en/spectacle/spectacle/index.html"));
        const bool opened = QDesktopServices::openUrl(url);
        qInfo().noquote() << "HELP_MENU_ACTION kind=1 handbook opened=" << opened
                          << "url=" << url.toString();
        break;
    }
    case 2:
        QWhatsThis::enterWhatsThisMode();
        qInfo().noquote() << "HELP_MENU_ACTION kind=2 whats_this=1";
        break;
    case 3: {
        const QUrl url(QStringLiteral(
            "https://bugs.kde.org/enter_bug.cgi?format=guided&product=spectacle&version=6.8.80"));
        const bool opened = QDesktopServices::openUrl(url);
        qInfo().noquote() << "HELP_MENU_ACTION kind=3 report_bug opened=" << opened
                          << "url=" << url.toString();
        break;
    }
    case 4:
        showSwitchLanguageDialog(anchor);
        break;
    case 5:
        showAboutSpectacleDialog(anchor);
        break;
    case 6:
    default:
        showAboutKdeDialog(anchor);
        break;
    }
}

void CaptureWindow::showPreferencesDialog()
{
    spectacle_qt_show_preferences_dialog();
}

QQmlEngine *spectacle_qt_shared_qml_engine()
{
    return sharedQmlEngine();
}
void CaptureWindow::showFontDialog()
{
    spectacle_qt_annotation_show_font_dialog(this, spectacle_qt_annotation_document_variant());
}
void CaptureWindow::showColorDialog(int option)
{
    spectacle_qt_annotation_show_color_dialog(this,
                                              spectacle_qt_annotation_document_variant(),
                                              option);
}
void CaptureWindow::applyTitlePreset(TitlePreset preset, const QString &fileName)
{
    setTitle(titlePresetString(preset, fileName));
}
void CaptureWindow::showPrintDialog()
{
    if (m_mode == Overlay) {
        if (auto *editor = selectionEditor(m_editor)) {
            editor->acceptSelection(0);
        }
        return;
    }
    spectacle_qt_annotation_sync_now();
    if (QObject *manager = exportManagerFor(m_engine)) {
        bool result = false;
        QMetaObject::invokeMethod(manager,
                                  "printImage",
                                  Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, result));
    }
}

void CaptureWindow::setBackgroundColorRole(QPalette::ColorRole role)
{
    m_backgroundColorRole = role;
    updateColor();
}

void CaptureWindow::updateColor()
{
    if (m_mode == Dialog || m_mode == Viewer) {
        setColor(QGuiApplication::palette().color(m_backgroundColorRole));
    }
}

void CaptureWindow::updateMinimumSize()
{
    QQuickItem *root = rootObject();
    if (!root) {
        return;
    }
    const QSize size{qRound(root->property("minimumWidth").toReal()),
                     qRound(root->property("minimumHeight").toReal())};
    if (size.width() > width()) {
        setWidth(size.width());
    }
    if (size.height() > height()) {
        setHeight(size.height());
    }
    if (size.width() > 0 && size.height() > 0) {
        setMinimumSize(size);
    }
}

void CaptureWindow::resizeEvent(QResizeEvent *event)
{
    QQuickView::resizeEvent(event);
    if (rootObject()) {
        rootObject()->setSize(size());
    }
}

bool CaptureWindow::event(QEvent *event)
{
    if (event->type() == QEvent::ApplicationPaletteChange) {
        updateColor();
    }
    if (m_mode == Viewer && (event->type() == QEvent::Hide || event->type() == QEvent::Close)) {
        if (width() > 0 && height() > 0) {
            const QSize screenSize = viewerScreenSize();
            spectacle_qt_store_viewer_window_size(screenSize.width(), screenSize.height(),
                                                  width(), height());
        }
    }
    return QQuickView::event(event);
}

QSize CaptureWindow::viewerScreenSize() const
{
    if (const QScreen *current = screen()) {
        return current->geometry().size();
    }
    if (m_screenToFollow) {
        return m_screenToFollow->geometry().size();
    }
    if (const QScreen *primary = QGuiApplication::primaryScreen()) {
        return primary->geometry().size();
    }
    return size();
}

void CaptureWindow::exposeEvent(QExposeEvent *event)
{
    QQuickView::exposeEvent(event);
    if (!isExposed()) {
        return;
    }
    maybeAllExposed();
}

void CaptureWindow::showEvent(QShowEvent *event)
{
    const bool hadToken = !s_activationToken.isEmpty();
    const QByteArray token = s_activationToken;
    if (hadToken) {
        qputenv("XDG_ACTIVATION_TOKEN", token);
        s_lastAppliedActivationToken = token;
    }
    QQuickView::showEvent(event);
    if (hadToken) {
        s_activationToken.clear();
        qunsetenv("XDG_ACTIVATION_TOKEN");
    }
    if (m_mode == Overlay) {
        syncGeometryWithScreen();
        requestActivate();
        maybeAllExposed();
    }
}

void CaptureWindow::mousePressEvent(QMouseEvent *event)
{
    requestActivate();
    QQuickView::mousePressEvent(event);
}

void CaptureWindow::syncGeometryWithScreen()
{
    if (m_mode != Overlay || !m_screenToFollow) {
        return;
    }
    const QRect screenRect = m_screenToFollow->geometry();
    setMinimumSize(screenRect.size());
    setMaximumSize(screenRect.size());
    setGeometry(screenRect);
    setScreen(m_screenToFollow);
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
}

void CaptureWindow::maybeAllExposed()
{
    if (m_mode != Overlay || s_captureWindows.isEmpty() || !s_captureWindows.contains(this)) {
        return;
    }
    qreal maxDpr = 0;
    int windowsExposed = 0;
    for (CaptureWindow *window : s_captureWindows) {
        if (!window->isExposed()) {
            return;
        }
        ++windowsExposed;
        maxDpr = std::max(maxDpr, window->devicePixelRatio());
    }
    if (windowsExposed != s_captureWindows.size()) {
        return;
    }
    const bool maxDprChanged = !qFuzzyCompare(s_maxDevicePixelRatio, maxDpr);
    s_maxDevicePixelRatio = maxDpr;
    if (s_resetPending) {
        s_resetPending = false;
        resetEditorFromWindows();
    }
    const auto windows = s_captureWindows;
    for (CaptureWindow *window : windows) {
        if (maxDprChanged) {
            Q_EMIT window->maxDevicePixelRatioChanged();
        }
        Q_EMIT window->allExposed();
    }
}

void CaptureWindow::resetEditorFromWindows()
{
    auto *editor = selectionEditor(m_editor);
    if (!editor || s_captureWindows.isEmpty()) {
        return;
    }
    const qreal dpr = s_maxDevicePixelRatio;
    QRectF rect;
    for (CaptureWindow *window : s_captureWindows) {
        rect |= mapFromPlatformRect(QRectF(window->geometry()), dpr);
    }
    editor->configureScreens(rect.x(), rect.y(), rect.width(), rect.height(), dpr);
    editor->reset();
}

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
    // ANN-38: antes de criar o AnnotationDocument (que instancia o
    // AnnotationConfig do KQuickImageEditor), aponta o KConfig para o
    // spectaclerc do Spectacle.
    spectacle_qt_annotation_init_config(spectacle_qt_config_path());
    // No C++ o AnnotationDocument é único no SpectacleCore e compartilhado por
    // todas as CaptureWindows; com o engine QML compartilhado, criamos o
    // prelude uma única vez (o parent é o engine para sobreviver às janelas).
    static QPointer<QObject> sharedPrelude;
    if (sharedPrelude) {
        m_prelude = sharedPrelude;
        const QVariant doc = sharedPrelude->property("doc");
        if (doc.value<QObject *>()) {
            spectacle_qt_annotation_attach(doc);
        }
        return;
    }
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
    QObject *prelude = component.create();
    if (prelude) {
        prelude->setParent(m_engine);
        sharedPrelude = prelude;
        m_prelude = prelude;
        const QVariant doc = prelude->property("doc");
        if (doc.value<QObject *>()) {
            // Garante que o singleton ExportManager exista antes de o
            // AnnotationBridge publicar a imagem inicial.
            exportManagerFor(m_engine);
            spectacle_qt_annotation_attach(doc);
            spectacle_qt_annotation_new_capture_from_file(imagePath);
        }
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

void CaptureWindow::keyPressEvent(QKeyEvent *event)
{
    // Eventos precisam ser processados primeiro pelos itens QML (igual ao
    // SpectacleWindow::keyPressEvent do C++).
    QQuickView::keyPressEvent(event);
    if (event->isAccepted()) {
        return;
    }
    m_pressedKeys = event->key() | int(event->modifiers());
}

void CaptureWindow::keyReleaseEvent(QKeyEvent *event)
{
    QQuickView::keyReleaseEvent(event);
    const bool preferences = event->matches(QKeySequence::Preferences)
        || (event->key() == Qt::Key_Comma
            && event->modifiers() == (Qt::ControlModifier | Qt::ShiftModifier));
    const bool newScreenshot = event->matches(QKeySequence::New);
    const bool helpContents = event->matches(QKeySequence::HelpContents);
    // Atalhos globais da janela continuam válidos mesmo quando o Qt Quick
    // marca o evento como aceito em plataformas sem tema de atalhos completo.
    if (event->isAccepted() && !preferences && !newScreenshot && !helpContents) {
        return;
    }
    const int currentKeys = event->key() | int(event->modifiers());
    if ((event->matches(QKeySequence::Quit)
         || event->matches(QKeySequence::Close)
         || event->matches(QKeySequence::Cancel))
        && m_pressedKeys == currentKeys) {
        event->accept();
        cancel();
    } else if (preferences) {
        event->accept();
        showPreferencesDialog();
    } else if (newScreenshot) {
        event->accept();
        spectacle_qt_core_take_new_screenshot();
    } else if (helpContents) {
        event->accept();
        spectacle_qt_show_help_action(1);
    }
    m_pressedKeys = 0;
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
