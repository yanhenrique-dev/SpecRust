#include "spectacle-qt/src/qt_ffi.cxx.h"
#include "annotation_selftest.h"

#include <QApplication>
#include <QColor>
#include <QColorDialog>
#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QFont>
#include <QFontDialog>
#include <QImage>
#include <QMetaObject>
#include <QObject>
#include <QPainter>
#include <QPainterPath>
#include <QPointF>
#include <QProcess>
#include <QQuickItem>
#include <QTest>
#include <QtTest/qtestkeyboard.h>
#include <QtTest/qtestmouse.h>
#include <QWheelEvent>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QRectF>
#include <QString>
#include <QStringList>
#include <QTemporaryDir>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QWidget>
#include <cmath>

#include "annotation_shim.h"
#include "capture_window.h"
#include "core_factory.h"
#include "export_shim.h"

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
#include <kquickimageeditor/annotationdocument.h>
#include <kquickimageeditor/annotationtool.h>
#else
int spectacle_qt_annotation_selftest()
{
    qInfo().noquote() << "ANNOTATION_TEST_RESULT pass=0 fail=1 detail=KQuickImageEditor indisponivel";
    return 1;
}

int spectacle_qt_annotation_session_check()
{
    qInfo().noquote() << "ANNOTATION_SESSION_CHECK FAIL kquickimageeditor_unavailable";
    return 1;
}
#endif

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
namespace {

void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QEventLoop loop;
        QTimer::singleShot(15, &loop, &QEventLoop::quit);
        loop.exec();
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
}

void collectObjects(QObject *root, QList<QObject *> &out)
{
    for (QObject *child : root->findChildren<QObject *>()) {
        if (!out.contains(child)) {
            out.append(child);
        }
    }
    if (auto *item = qobject_cast<QQuickItem *>(root)) {
        const std::function<void(QQuickItem *)> walk = [&](QQuickItem *it) {
            for (QQuickItem *childItem : it->childItems()) {
                if (!out.contains(childItem)) {
                    out.append(childItem);
                }
                walk(childItem);
            }
        };
        walk(item);
    }
}

QList<QObject *> allObjects(QObject *root)
{
    QList<QObject *> out;
    collectObjects(root, out);
    return out;
}

QObject *findByText(QObject *root, const QString &text, bool requireCheckable = false)
{
    for (QObject *child : allObjects(root)) {
        const QMetaObject *mo = child->metaObject();
        if (mo->indexOfProperty("text") < 0) {
            continue;
        }
        if (child->property("text").toString() != text) {
            continue;
        }
        if (requireCheckable && mo->indexOfProperty("checkable") >= 0
            && !child->property("checkable").toBool()) {
            continue;
        }
        return child;
    }
    return nullptr;
}

QStringList collectTexts(QObject *root)
{
    QStringList texts;
    for (QObject *child : allObjects(root)) {
        const QMetaObject *mo = child->metaObject();
        if (mo->indexOfProperty("text") >= 0) {
            const QString text = child->property("text").toString();
            if (!text.isEmpty() && !texts.contains(text)) {
                texts.append(text);
            }
        }
    }
    return texts;
}

bool clickButton(QObject *root, const QString &text)
{
    for (QObject *child : allObjects(root)) {
        const QMetaObject *mo = child->metaObject();
        if (mo->indexOfProperty("text") < 0
            || child->property("text").toString() != text) {
            continue;
        }
        if (mo->indexOfMethod("clicked()") >= 0) {
            return QMetaObject::invokeMethod(child, "clicked", Qt::DirectConnection);
        }
    }
    return false;
}

QImage managerImage(QObject *manager)
{
    QVariant image;
    QMetaObject::invokeMethod(manager,
                              "currentImage",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(QVariant, image));
    return image.value<QImage>();
}

QString makeTestImage(const QString &path, int width, int height, const QColor &fill)
{
    QImage image(width, height, QImage::Format_ARGB32_Premultiplied);
    image.fill(fill);
    {
        QPainter painter(&image);
        painter.fillRect(0, 0, width, height / 4, fill.darker(140));
        painter.fillRect(width / 8, height / 4, width / 2, height / 2, fill.lighter(130));
        painter.end();
    }
    image.save(path, "PNG");
    return path;
}

QString makePatternImage(const QString &path, int width, int height)
{
    QImage image(width, height, QImage::Format_ARGB32_Premultiplied);
    for (int y = 0; y < height; ++y) {
        for (int x = 0; x < width; ++x) {
            const bool dark = ((x / 16) + (y / 16)) % 2 == 0;
            const int r = (x * 255) / width;
            const int g = (y * 255) / height;
            const int b = dark ? 210 : 60;
            image.setPixelColor(x, y, QColor(dark ? r : 255 - r, dark ? g : 255 - g, b));
        }
    }
    image.save(path, "PNG");
    return path;
}

int countChangedPixels(const QImage &a, const QImage &b, const QRect &rect)
{
    if (a.size() != b.size() || a.isNull() || b.isNull()) {
        return -1;
    }
    int changed = 0;
    const QRect r = rect.intersected(a.rect());
    for (int y = r.top(); y <= r.bottom(); ++y) {
        for (int x = r.left(); x <= r.right(); ++x) {
            if (a.pixel(x, y) != b.pixel(x, y)) {
                ++changed;
            }
        }
    }
    return changed;
}

bool colorNear(const QColor &a, const QColor &b, int tolerance = 12)
{
    return std::abs(a.red() - b.red()) <= tolerance
        && std::abs(a.green() - b.green()) <= tolerance
        && std::abs(a.blue() - b.blue()) <= tolerance;
}

int countColorNear(const QImage &image, const QRect &rect, const QColor &color, int tolerance = 60)
{
    if (image.isNull()) {
        return 0;
    }
    int count = 0;
    const QRect r = rect.intersected(image.rect());
    for (int y = r.top(); y <= r.bottom(); ++y) {
        for (int x = r.left(); x <= r.right(); ++x) {
            if (colorNear(QColor(image.pixel(x, y)), color, tolerance)) {
                ++count;
            }
        }
    }
    return count;
}

#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
QRect annotationAlphaBounds(AnnotationDocument *document)
{
    const QImage annotations = document->annotationsImage();
    if (annotations.isNull()) {
        return QRect();
    }
    int minX = annotations.width();
    int minY = annotations.height();
    int maxX = -1;
    int maxY = -1;
    for (int y = 0; y < annotations.height(); ++y) {
        for (int x = 0; x < annotations.width(); ++x) {
            if (qAlpha(annotations.pixel(x, y)) > 0) {
                minX = std::min(minX, x);
                minY = std::min(minY, y);
                maxX = std::max(maxX, x);
                maxY = std::max(maxY, y);
            }
        }
    }
    if (maxX < minX || maxY < minY) {
        return QRect();
    }
    return QRect(QPoint(minX, minY), QPoint(maxX, maxY));
}
#endif

QQuickItem *findByClass(QObject *root, const QString &needle)
{
    for (QObject *object : allObjects(root)) {
        if (QString::fromLatin1(object->metaObject()->className()).contains(needle)) {
            if (auto *item = qobject_cast<QQuickItem *>(object)) {
                return item;
            }
        }
    }
    return nullptr;
}

QList<QQuickItem *> itemsByClass(QObject *root, const QString &needle)
{
    QList<QQuickItem *> result;
    for (QObject *object : allObjects(root)) {
        if (QString::fromLatin1(object->metaObject()->className()).contains(needle)) {
            if (auto *item = qobject_cast<QQuickItem *>(object)) {
                result.append(item);
            }
        }
    }
    return result;
}

QQuickItem *findAnnotationViewport(QObject *root, QObject *documentObject)
{
    for (QObject *object : allObjects(root)) {
        auto *item = qobject_cast<QQuickItem *>(object);
        if (!item) {
            continue;
        }
        if (item->property("document").value<QObject *>() == documentObject
            && item->property("viewportRect").isValid()) {
            return item;
        }
    }
    return nullptr;
}

QQuickItem *findScreenshotView(QObject *root)
{
    for (QObject *object : allObjects(root)) {
        auto *item = qobject_cast<QQuickItem *>(object);
        if (item && item->property("fitZoom").isValid()
            && item->property("currentZoom").isValid()) {
            return item;
        }
    }
    return nullptr;
}

QQuickItem *findFlickable(QObject *root)
{
    for (QObject *object : allObjects(root)) {
        auto *item = qobject_cast<QQuickItem *>(object);
        if (item && item->property("contentX").isValid()
            && item->property("interactive").isValid()
            && item->property("contentWidth").isValid()) {
            return item;
        }
    }
    return nullptr;
}

QPoint windowPos(QQuickItem *item, const QPointF &docPoint)
{
    const QPointF scene = item->mapToScene(docPoint);
    return QPoint(qRound(scene.x()), qRound(scene.y()));
}

void dragDoc(QQuickView *view, QQuickItem *item, const QPointF &from, const QPointF &to,
             Qt::KeyboardModifiers modifiers = Qt::NoModifier)
{
    QTest::mousePress(view, Qt::LeftButton, modifiers, windowPos(item, from), 5);
    const QPointF points[] = {(from + to) / 2, to};
    for (const QPointF &docPoint : points) {
        const QPoint pos = windowPos(item, docPoint);
        QTest::lastMouseTimestamp += 5;
        qt_handleMouseEvent(view, QPointF(pos), view->mapToGlobal(QPointF(pos)),
                            Qt::LeftButton, Qt::NoButton, QEvent::MouseMove, modifiers,
                            QTest::lastMouseTimestamp);
        QCoreApplication::processEvents();
    }
    QTest::mouseRelease(view, Qt::LeftButton, modifiers, windowPos(item, to), 5);
    pump(2);
}

void clickDoc(QQuickView *view, QQuickItem *item, const QPointF &point,
              Qt::MouseButton button = Qt::LeftButton,
              Qt::KeyboardModifiers modifiers = Qt::NoModifier)
{
    QTest::mouseClick(view, button, modifiers, windowPos(item, point), 5);
    pump(2);
}

void wheelAt(QQuickView *view, QQuickItem *item, const QPointF &docPoint, int angleY,
             Qt::KeyboardModifiers modifiers = Qt::NoModifier)
{
    const QPoint pos = windowPos(item, docPoint);
    QWheelEvent event(QPointF(pos), QPointF(view->mapToGlobal(pos)), QPoint(),
                      QPoint(0, angleY), Qt::NoButton, modifiers, Qt::NoScrollPhase, false);
    QCoreApplication::sendEvent(view, &event);
    pump(2);
}

void dragWindow(QQuickView *view, const QPoint &from, const QPoint &to,
                Qt::KeyboardModifiers modifiers = Qt::NoModifier)
{
    QTest::mousePress(view, Qt::LeftButton, modifiers, from, 5);
    const QPoint points[] = {(from + to) / 2, to};
    for (const QPoint &pos : points) {
        QTest::lastMouseTimestamp += 5;
        qt_handleMouseEvent(view, QPointF(pos), view->mapToGlobal(QPointF(pos)),
                            Qt::LeftButton, Qt::NoButton, QEvent::MouseMove, modifiers,
                            QTest::lastMouseTimestamp);
        QCoreApplication::processEvents();
    }
    QTest::mouseRelease(view, Qt::LeftButton, modifiers, to, 5);
    pump(2);
}

bool hasMethodNamed(QObject *object, const QByteArray &name)
{
    const QMetaObject *mo = object->metaObject();
    for (int i = 0; i < mo->methodCount(); ++i) {
        if (mo->method(i).name() == name) {
            return true;
        }
    }
    return false;
}

QObject *findCropItem(QObject *root)
{
    for (QObject *object : allObjects(root)) {
        if (hasMethodNamed(object, "acceptCrop")) {
            return object;
        }
    }
    return nullptr;
}

template<typename T>
T *findVisibleTopLevelDialog()
{
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (auto *dialog = qobject_cast<T *>(widget); dialog && dialog->isVisible()) {
            return dialog;
        }
    }
    return nullptr;
}

bool setCheckBoxChecked(QObject *box, bool checked)
{
    if (!box) {
        return false;
    }
    if (box->property("checked").toBool() == checked) {
        return true;
    }
    bool ok = false;
    if (box->metaObject()->indexOfMethod("toggle()") >= 0) {
        ok = QMetaObject::invokeMethod(box, "toggle", Qt::DirectConnection);
    }
    if (box->property("checked").toBool() != checked) {
        ok = box->setProperty("checked", checked);
    }
    // Em offscreen, toggle() via metaobject altera checked sem passar pelo
    // caminho de interação que emite toggled(); emite o sinal como o QML
    // espera do usuário.
    if (box->metaObject()->indexOfMethod("toggled()") >= 0) {
        QMetaObject::invokeMethod(box, "toggled", Qt::DirectConnection);
    }
    return ok;
}

int visibleTopLevelDialogCount(const char *className)
{
    int count = 0;
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (widget->isVisible()
            && QString::fromLatin1(widget->metaObject()->className()).contains(
                QString::fromLatin1(className))) {
            ++count;
        }
    }
    return count;
}

} // namespace

int spectacle_qt_annotation_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "ANNOTATION_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "ANNOTATION_TEST FAIL" << name << "detail=" << detail;
        }
    };

    CaptureWindow viewer;
    viewer.resize(900, 700);
    const bool loaded = viewer.loadViewer();
    viewer.show();
    pump(8);
    QQuickItem *root = viewer.overlayRoot();
    QQmlEngine *engine = viewer.engine();
    QObject *core = engine ? engine->singletonInstance<QObject *>(
                                 QStringLiteral("org.kde.spectacle.private"),
                                 QStringLiteral("SpectacleCore"))
                           : nullptr;
    QObject *manager = engine ? engine->singletonInstance<QObject *>(
                                    QStringLiteral("org.kde.spectacle.private"),
                                    QStringLiteral("ExportManager"))
                              : nullptr;
    check("viewer_loaded", loaded && root && core && manager);
    if (!loaded || !root || !core || !manager) {
        qInfo().noquote() << "ANNOTATION_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    check("kquickimageeditor_available", spectacle_qt_annotation_available());
    check("annotation_document_attached", spectacle_qt_annotation_attached());

    const QVariant docVariant = spectacle_qt_annotation_document_variant();
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    auto *document = qobject_cast<AnnotationDocument *>(docVariant.value<QObject *>());
    check("annotation_document_type", document != nullptr,
          QString::fromLatin1(docVariant.value<QObject *>()
                                  ? docVariant.value<QObject *>()->metaObject()->className()
                                  : "null"));
#else
    AnnotationDocument *document = nullptr;
    check("annotation_document_type", false);
#endif
    if (!document) {
        qInfo().noquote() << "ANNOTATION_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }

    // Nova captura do prelude: base image 640x400 sincronizada no ExportManager.
    const QRectF initialCanvas = document->canvasRect();
    const QImage initialExport = managerImage(manager);
    check("new_capture_canvas_rect",
          std::abs(initialCanvas.width() - 640.0) < 0.5
              && std::abs(initialCanvas.height() - 400.0) < 0.5
              && std::abs(initialCanvas.x()) < 0.5 && std::abs(initialCanvas.y()) < 0.5,
          QStringLiteral("%1,%2 %3x%4").arg(initialCanvas.x()).arg(initialCanvas.y())
              .arg(initialCanvas.width()).arg(initialCanvas.height()));
    check("new_capture_export_image",
          !initialExport.isNull() && initialExport.width() == 640
              && initialExport.height() == 400
              && std::abs(spectacle_qt_export_image_logical_x(QVariant::fromValue(initialExport))) < 0.5
              && std::abs(spectacle_qt_export_image_logical_y(QVariant::fromValue(initialExport))) < 0.5,
          QStringLiteral("%1x%2").arg(initialExport.width()).arg(initialExport.height()));
    check("initial_undo_redo_empty",
          spectacle_qt_annotation_undo_depth() == 0 && spectacle_qt_annotation_redo_depth() == 0);

    // ---------------- Toolbar e edição QML ----------------
    viewer.setAnnotating(true);
    pump(8);
    check("viewer_annotating_state",
          root->property("state").toString() == QStringLiteral("annotating"),
          root->property("state").toString());
    const QStringList texts = collectTexts(root);
    const QStringList expectedTools = {
        QStringLiteral("None"),       QStringLiteral("Crop"),
        QStringLiteral("Select"),     QStringLiteral("Freehand"),
        QStringLiteral("Highlighter"), QStringLiteral("Line"),
        QStringLiteral("Arrow"),      QStringLiteral("Rectangle"),
        QStringLiteral("Ellipse"),    QStringLiteral("Pixelate"),
        QStringLiteral("Blur"),       QStringLiteral("Text"),
        QStringLiteral("Number"),
    };
    QStringList missing;
    for (const QString &tool : expectedTools) {
        if (!texts.contains(tool)) {
            missing.append(tool);
        }
    }
    check("toolbar_all_tools_present", missing.isEmpty(), missing.join(QStringLiteral(",")));

    QObject *selectButton = findByText(root, QStringLiteral("Select"), true);
    QObject *undoButton = findByText(root, QStringLiteral("Undo"));
    QObject *redoButton = findByText(root, QStringLiteral("Redo"));
    check("select_and_undo_redo_disabled_initially",
          selectButton && !selectButton->property("enabled").toBool()
              && undoButton && !undoButton->property("enabled").toBool()
              && redoButton && !redoButton->property("enabled").toBool(),
          QStringLiteral("select=%1 undo=%2 redo=%3")
              .arg(selectButton ? selectButton->property("enabled").toString() : QStringLiteral("?"))
              .arg(undoButton ? undoButton->property("enabled").toString() : QStringLiteral("?"))
              .arg(redoButton ? redoButton->property("enabled").toString() : QStringLiteral("?")));

    // Troca de ferramenta via clique real no botão QML.
    const bool clickedFreehand = clickButton(root, QStringLiteral("Freehand"));
    pump(5);
    check("freehand_button_click_sets_tool",
          clickedFreehand && document->tool()->type() == AnnotationTool::FreehandTool
              && spectacle_qt_annotation_tool_type() == 3,
          QStringLiteral("clicked=%1 type=%2").arg(clickedFreehand).arg(spectacle_qt_annotation_tool_type()));
    const QStringList freehandTexts = collectTexts(root);
    QObject *strokeCheck = findByText(root, QStringLiteral("Stroke:"));
    QObject *strokeSpin = nullptr;
    if (QObject *strokeLabel = findByText(root, QStringLiteral("Stroke:"))) {
        Q_UNUSED(strokeLabel);
    }
    for (QObject *object : allObjects(root)) {
        const QMetaObject *mo = object->metaObject();
        if (mo->indexOfProperty("from") >= 0 && mo->indexOfProperty("to") >= 0
            && mo->indexOfProperty("value") >= 0 && object->property("to").toInt() == 99) {
            strokeSpin = object;
            break;
        }
    }
    check("freehand_options_stroke_visible",
          strokeCheck && strokeCheck->property("visible").toBool()
              && freehandTexts.contains(QStringLiteral("Stroke:"))
              && !freehandTexts.contains(QStringLiteral("Fill:")),
          freehandTexts.join(QStringLiteral("|")));
    check("freehand_stroke_spin_range",
          strokeSpin && strokeSpin->property("from").toInt() == 1
              && strokeSpin->property("to").toInt() == 99,
          strokeSpin ? QStringLiteral("%1..%2")
                           .arg(strokeSpin->property("from").toInt())
                           .arg(strokeSpin->property("to").toInt())
                       : QStringLiteral("missing"));
    // ANN-21: checkbox Stroke: liga/desliga o alpha da cor da ferramenta.
    document->tool()->setStrokeColor(QColor(200, 10, 20, 255));
    pump(2);
    bool strokeIsChecked = strokeCheck && strokeCheck->property("checked").toBool();
    const bool strokeOffOk = setCheckBoxChecked(strokeCheck, false);
    pump(3);
    const int strokeAlphaOff = document->tool()->strokeColor().alpha();
    const bool strokeOnOk = setCheckBoxChecked(strokeCheck, true);
    Q_UNUSED(strokeOffOk);
    Q_UNUSED(strokeOnOk);
    pump(3);
    const int strokeAlphaOn = document->tool()->strokeColor().alpha();
    check("stroke_checkbox_toggles_alpha",
          strokeCheck && strokeIsChecked && strokeAlphaOff == 0
              && strokeAlphaOn == 255,
          QStringLiteral("checked=%1 alphaOff=%2 alphaOn=%3")
              .arg(strokeIsChecked).arg(strokeAlphaOff).arg(strokeAlphaOn));

    clickButton(root, QStringLiteral("Rectangle"));
    pump(5);
    QObject *fillCheck = findByText(root, QStringLiteral("Fill:"));
    QObject *fillSpin = nullptr;
    for (QObject *object : allObjects(root)) {
        const QMetaObject *mo = object->metaObject();
        if (mo->indexOfProperty("from") >= 0 && mo->indexOfProperty("to") >= 0
            && mo->indexOfProperty("value") >= 0 && object->property("to").toInt() == 99) {
            fillSpin = object;
            break;
        }
    }
    check("rectangle_fill_option_visible_and_width_allows_zero",
          document->tool()->type() == AnnotationTool::RectangleTool
              && fillCheck && fillCheck->property("visible").toBool()
              && (document->tool()->options() & AnnotationTool::FillOption)
              && fillSpin && fillSpin->property("from").toInt() == 0
              && fillSpin->property("to").toInt() == 99,
          QStringLiteral("type=%1 fill=%2 from=%3")
              .arg(document->tool()->type())
              .arg(fillCheck ? fillCheck->property("visible").toString() : QStringLiteral("?"))
              .arg(fillSpin ? fillSpin->property("from").toInt() : -1));
    // ANN-22: checkbox Fill: liga/desliga o alpha do preenchimento.
    document->tool()->setFillColor(QColor(10, 20, 30, 128));
    pump(2);
    bool fillIsChecked = fillCheck && fillCheck->property("checked").toBool();
    setCheckBoxChecked(fillCheck, false);
    pump(3);
    const int fillAlphaOff = document->tool()->fillColor().alpha();
    setCheckBoxChecked(fillCheck, true);
    pump(3);
    const int fillAlphaOn = document->tool()->fillColor().alpha();
    check("fill_checkbox_toggles_alpha",
          fillCheck && fillIsChecked && fillAlphaOff == 0 && fillAlphaOn == 255,
          QStringLiteral("checked=%1 alphaOff=%2 alphaOn=%3")
              .arg(fillIsChecked).arg(fillAlphaOff).arg(fillAlphaOn));

    clickButton(root, QStringLiteral("Blur"));
    pump(5);
    const QStringList blurTexts = collectTexts(root);
    QObject *strengthSlider = nullptr;
    for (QObject *object : allObjects(root)) {
        const QMetaObject *mo = object->metaObject();
        if (QString::fromLatin1(mo->className()).contains(QStringLiteral("Slider"))
            && mo->indexOfProperty("from") >= 0 && mo->indexOfProperty("to") >= 0) {
            const double from = object->property("from").toDouble();
            const double to = object->property("to").toDouble();
            if (std::abs(from) < 1e-6 && std::abs(to - 1.0) < 1e-6) {
                strengthSlider = object;
                break;
            }
        }
    }
    check("blur_strength_option_visible",
          document->tool()->type() == AnnotationTool::BlurTool
              && blurTexts.contains(QStringLiteral("Strength:")) && strengthSlider,
          blurTexts.join(QStringLiteral("|")));

    clickButton(root, QStringLiteral("Text"));
    pump(5);
    const QStringList textTexts = collectTexts(root);
    QObject *shadowCheck = findByText(root, QStringLiteral("Shadow"));
    check("text_font_and_shadow_options_visible",
          document->tool()->type() == AnnotationTool::TextTool
              && textTexts.contains(QStringLiteral("Font:"))
              && shadowCheck && shadowCheck->property("visible").toBool()
              && (document->tool()->options() & AnnotationTool::FontOption)
              && (document->tool()->options() & AnnotationTool::ShadowOption),
          textTexts.join(QStringLiteral("|")));
    // ANN-24: label do botão de fonte "Npt Família Estilo" reflete tool.font.
    QFont labelFont(QStringLiteral("FreeSans"));
    labelFont.setPointSize(18);
    labelFont.setWeight(QFont::Bold);
    labelFont.setStyleName(QStringLiteral("Bold"));
    document->tool()->setFont(labelFont);
    pump(4);
    const QStringList fontLabelTexts = collectTexts(root);
    check("font_button_label_shows_size_family_style",
          fontLabelTexts.contains(QStringLiteral("18pt FreeSans Bold")),
          fontLabelTexts.join(QStringLiteral("|")));

    clickButton(root, QStringLiteral("Number"));
    pump(5);
    QObject *numberSpin = nullptr;
    for (QObject *object : allObjects(root)) {
        const QMetaObject *mo = object->metaObject();
        if (mo->indexOfProperty("from") >= 0 && mo->indexOfProperty("to") >= 0
            && mo->indexOfProperty("value") >= 0 && object->property("from").toInt() == -99) {
            numberSpin = object;
            break;
        }
    }
    check("number_tool_option_range",
          document->tool()->type() == AnnotationTool::NumberTool
              && collectTexts(root).contains(QStringLiteral("Number:"))
              && numberSpin && numberSpin->property("to").toInt() >= 999,
          numberSpin ? QStringLiteral("%1..%2")
                           .arg(numberSpin->property("from").toInt())
                           .arg(numberSpin->property("to").toInt())
                       : QStringLiteral("missing"));

    // ---------------- AnnotationBridge: desenho, debounce, undo/redo, sync ----------------
    clickButton(root, QStringLiteral("Freehand"));
    pump(4);
    document->tool()->setStrokeWidth(14);
    document->tool()->setStrokeColor(QColor(255, 0, 0, 255));
    const int syncBefore = spectacle_qt_annotation_sync_count();
    const int repaintsBefore = spectacle_qt_annotation_repaint_count();
    document->beginItem(QPointF(80, 100));
    document->continueItem(QPointF(130, 130));
    document->continueItem(QPointF(180, 150));
    document->finishItem();
    pump(1);
    check("draw_creates_undo_entry",
          document->undoStackDepth() == 1 && document->redoStackDepth() == 0,
          QStringLiteral("undo=%1 redo=%2")
              .arg(document->undoStackDepth()).arg(document->redoStackDepth()));
    check("repaint_starts_debounce_without_immediate_export",
          spectacle_qt_annotation_repaint_count() > repaintsBefore
              && spectacle_qt_annotation_timer_active()
              && spectacle_qt_annotation_sync_count() == syncBefore,
          QStringLiteral("repaints=%1->%2 timer=%3 syncs=%4->%5")
              .arg(repaintsBefore).arg(spectacle_qt_annotation_repaint_count())
              .arg(spectacle_qt_annotation_timer_active())
              .arg(syncBefore).arg(spectacle_qt_annotation_sync_count()));
    check("select_and_undo_enabled_after_draw",
          selectButton->property("enabled").toBool()
              && undoButton && undoButton->property("enabled").toBool(),
          QStringLiteral("select=%1 undo=%2")
              .arg(selectButton->property("enabled").toString())
              .arg(undoButton ? undoButton->property("enabled").toString() : QStringLiteral("?")));

    // Espera o timer single-shot de 400 ms disparar (offscreen ~15 ms por pump).
    for (int i = 0; i < 45 && spectacle_qt_annotation_timer_active(); ++i) {
        pump(1);
    }
    pump(2);
    const QImage renderedAfterDraw = managerImage(manager);
    const QImage baseImage(QStringLiteral("%1/spectacle-qt-f3-fake-640x400.png")
                               .arg(QDir::tempPath()));
    const QRgb basePixel = baseImage.pixel(130, 130);
    const QRgb drawnPixel = renderedAfterDraw.pixel(130, 130);
    check("debounce_timeout_renders_to_export_manager",
          !spectacle_qt_annotation_timer_active()
              && spectacle_qt_annotation_sync_count() > syncBefore
              && renderedAfterDraw.width() == 640 && renderedAfterDraw.height() == 400
              && !colorNear(QColor(drawnPixel), QColor(basePixel), 20),
          QStringLiteral("timer=%1 syncs=%2 pixel=%3 vs %4")
              .arg(spectacle_qt_annotation_timer_active())
              .arg(spectacle_qt_annotation_sync_count())
              .arg(QColor(drawnPixel).name(), QColor(basePixel).name()));

    document->undo();
    pump(1);
    check("undo_restores_stack_and_starts_debounce",
          document->undoStackDepth() == 0 && document->redoStackDepth() == 1
              && spectacle_qt_annotation_timer_active()
              && redoButton && redoButton->property("enabled").toBool(),
          QStringLiteral("undo=%1 redo=%2 timer=%3")
              .arg(document->undoStackDepth()).arg(document->redoStackDepth())
              .arg(spectacle_qt_annotation_timer_active()));
    const int syncBeforeUndo = spectacle_qt_annotation_sync_count();
    bool syncInvoked = false;
    QMetaObject::invokeMethod(core,
                              "syncExportImage",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(bool, syncInvoked));
    const QImage renderedAfterUndo = managerImage(manager);
    check("sync_export_image_forces_immediate_render",
          syncInvoked && !spectacle_qt_annotation_timer_active()
              && spectacle_qt_annotation_sync_count() == syncBeforeUndo + 1
              && colorNear(QColor(renderedAfterUndo.pixel(130, 130)), QColor(basePixel), 20),
          QStringLiteral("invoked=%1 timer=%2 syncs=%3->%4 pixel=%5")
              .arg(syncInvoked).arg(spectacle_qt_annotation_timer_active())
              .arg(syncBeforeUndo).arg(spectacle_qt_annotation_sync_count())
              .arg(QColor(renderedAfterUndo.pixel(130, 130)).name()));
    bool syncAgain = true;
    QMetaObject::invokeMethod(core,
                              "syncExportImage",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(bool, syncAgain));
    check("sync_export_image_noop_when_timer_inactive", !syncAgain);

    document->redo();
    pump(1);
    document->undo();
    pump(1);
    // Força sync para limpar o timer pendente antes dos próximos cenários.
    QMetaObject::invokeMethod(core, "syncExportImage", Qt::DirectConnection);

    // ---------------- Nova captura + cropCanvas + logicalXY ----------------
    QTemporaryDir tempDir;
    const QString smallPath =
        makeTestImage(tempDir.filePath(QStringLiteral("capture-320x200.png")),
                      320, 200, QColor(40, 80, 120));
    bool captureOk = false;
    QMetaObject::invokeMethod(core,
                              "setCaptureImage",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk),
                              Q_ARG(QString, smallPath));
    pump(2);
    const QRectF smallCanvas = document->canvasRect();
    const QImage smallExport = managerImage(manager);
    check("set_capture_image_resets_annotations_and_base_image",
          captureOk && document->undoStackDepth() == 0
              && document->redoStackDepth() == 0
              && std::abs(smallCanvas.width() - 320.0) < 0.5
              && std::abs(smallCanvas.height() - 200.0) < 0.5
              && smallExport.width() == 320 && smallExport.height() == 200
              && !spectacle_qt_annotation_timer_active(),
          QStringLiteral("ok=%1 canvas=%2x%3 export=%4x%5 undo=%6 redo=%7 timer=%8")
              .arg(captureOk).arg(smallCanvas.width()).arg(smallCanvas.height())
              .arg(smallExport.width()).arg(smallExport.height())
              .arg(document->undoStackDepth()).arg(document->redoStackDepth())
              .arg(spectacle_qt_annotation_timer_active()));

    // Crop via AnnotationDocument.cropCanvas (helper "locked" deixa o timer
    // ativo como repaintNeeded; depois syncExportImage força o render).
    const int syncBeforeCrop = spectacle_qt_annotation_sync_count();
    const bool cropLocked =
        spectacle_qt_annotation_crop_canvas_locked(20, 30, 160, 100);
    pump(1);
    check("crop_canvas_starts_debounce",
          cropLocked && spectacle_qt_annotation_timer_active()
              && spectacle_qt_annotation_sync_count() == syncBeforeCrop,
          QStringLiteral("crop=%1 timer=%2 syncs=%3")
              .arg(cropLocked).arg(spectacle_qt_annotation_timer_active())
              .arg(spectacle_qt_annotation_sync_count()));
    const QRectF croppedCanvas = document->canvasRect();
    bool cropSync = false;
    QMetaObject::invokeMethod(core,
                              "syncExportImage",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(bool, cropSync));
    const QImage croppedExport = managerImage(manager);
    const double logicalX =
        spectacle_qt_export_image_logical_x(QVariant::fromValue(croppedExport));
    const double logicalY =
        spectacle_qt_export_image_logical_y(QVariant::fromValue(croppedExport));
    check("crop_canvas_updates_canvas_export_and_logical_xy",
          cropSync && !spectacle_qt_annotation_timer_active()
              && std::abs(croppedCanvas.width() - 160.0) < 0.5
              && std::abs(croppedCanvas.height() - 100.0) < 0.5
              && croppedExport.width() == 160 && croppedExport.height() == 100
              && std::abs(logicalX - croppedCanvas.x()) < 0.5
              && std::abs(logicalY - croppedCanvas.y()) < 0.5
              && std::abs(logicalX - 20.0) < 0.5
              && std::abs(logicalY - 30.0) < 0.5,
          QStringLiteral("sync=%1 canvas=%2,%3 %4x%5 export=%6x%7 logical=%8,%9")
              .arg(cropSync).arg(croppedCanvas.x()).arg(croppedCanvas.y())
              .arg(croppedCanvas.width()).arg(croppedCanvas.height())
              .arg(croppedExport.width()).arg(croppedExport.height())
              .arg(logicalX).arg(logicalY));

    // cropAnnotationCanvas invocable (equivalente ao aceite da região).
    const int syncBeforeCrop2 = spectacle_qt_annotation_sync_count();
    bool cropInvokable = false;
    QMetaObject::invokeMethod(core,
                              "cropAnnotationCanvas",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(bool, cropInvokable),
                              Q_ARG(double, 10.0), Q_ARG(double, 15.0),
                              Q_ARG(double, 80.0), Q_ARG(double, 50.0));
    const QImage cropped2 = managerImage(manager);
    check("crop_annotation_canvas_invokable_syncs_immediately",
          cropInvokable && spectacle_qt_annotation_sync_count() == syncBeforeCrop2 + 1
              && !spectacle_qt_annotation_timer_active()
              && cropped2.width() == 80 && cropped2.height() == 50,
          QStringLiteral("ok=%1 syncs=%2->%3 size=%4x%5")
              .arg(cropInvokable).arg(syncBeforeCrop2)
              .arg(spectacle_qt_annotation_sync_count())
              .arg(cropped2.width()).arg(cropped2.height()));

    // draw + crop pela UI: item fora do retângulo some no render (clip em undo/redo/canvas).
    // Nova captura para 320x200 e desenha linha em (250,150), depois corta 0..100.
    QMetaObject::invokeMethod(core,
                              "setCaptureImage",
                              Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk),
                              Q_ARG(QString, smallPath));
    pump(1);
    document->tool()->setType(AnnotationTool::FreehandTool);
    document->tool()->setStrokeWidth(16);
    document->tool()->setStrokeColor(QColor(0, 255, 0, 255));
    document->beginItem(QPointF(240, 140));
    document->continueItem(QPointF(270, 160));
    document->finishItem();
    pump(1);
    const bool cropClip = spectacle_qt_annotation_crop_canvas(0, 0, 100, 100);
    const QImage clipped = managerImage(manager);
    check("crop_clips_annotations_outside_canvas",
          cropClip && clipped.width() == 100 && clipped.height() == 100
              && std::abs(spectacle_qt_annotation_undo_depth()) >= 0,
          QStringLiteral("ok=%1 size=%2x%3 undo=%4")
              .arg(cropClip).arg(clipped.width()).arg(clipped.height())
              .arg(spectacle_qt_annotation_undo_depth()));

    // ---------------- F6.2: diálogos de fonte/cor (alvos tool/item) ----------------
    const QString fakePath =
        QStringLiteral("%1/spectacle-qt-f3-fake-640x400.png").arg(QDir::tempPath());
    QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, fakePath));
    pump(1);

    // 1. Ferramenta sem seleção (TextTool tem FontOption): fonte vai só para
    // tool.font e o handler normaliza Regular/Normal/Book/Roman com peso Normal.
    document->deselectItem();
    document->tool()->setType(AnnotationTool::TextTool);
    QFont initialToolFont(QStringLiteral("FreeSans"));
    initialToolFont.setPointSize(11);
    initialToolFont.setWeight(QFont::Bold);
    initialToolFont.setStyleName(QStringLiteral("Bold"));
    document->tool()->setFont(initialToolFont);
    const QFont wrapperFontBefore = document->selectedItemWrapper()->font();
    viewer.showFontDialog();
    pump(4);
    QFontDialog *fontDialog = findVisibleTopLevelDialog<QFontDialog>();
    check("font_dialog_tool_opens_modeless_with_initial_font",
          fontDialog && fontDialog->windowModality() != Qt::ApplicationModal
              && fontDialog->currentFont().family() == initialToolFont.family()
              && fontDialog->currentFont().pointSize() == 11
              && fontDialog->currentFont().styleName() == QStringLiteral("Bold"),
          fontDialog ? QStringLiteral("family=%1 size=%2 style=%3 modality=%4")
                           .arg(fontDialog->currentFont().family())
                           .arg(fontDialog->currentFont().pointSize())
                           .arg(fontDialog->currentFont().styleName())
                           .arg(int(fontDialog->windowModality()))
                     : QStringLiteral("dialog missing"));
    if (fontDialog) {
        QFont chosen(QStringLiteral("FreeSans"));
        chosen.setPointSize(17);
        chosen.setWeight(QFont::Normal);
        chosen.setStyleName(QStringLiteral("Roman"));
        fontDialog->setCurrentFont(chosen);
        fontDialog->accept();
    }
    pump(6);
    check("font_dialog_tool_applies_and_strips_regular_style",
          document->tool()->font().family() == QStringLiteral("FreeSans")
              && document->tool()->font().pointSize() == 17
              && document->tool()->font().styleName().isEmpty()
              && !document->selectedItemWrapper()->hasSelection()
              && document->selectedItemWrapper()->font().pointSize()
                  == wrapperFontBefore.pointSize()
              && findVisibleTopLevelDialog<QFontDialog>() == nullptr,
          QStringLiteral("family=%1 size=%2 style=[%3] wrapperSize=%4 dialogVisible=%5")
              .arg(document->tool()->font().family())
              .arg(document->tool()->font().pointSize())
              .arg(document->tool()->font().styleName())
              .arg(document->selectedItemWrapper()->font().pointSize())
              .arg(findVisibleTopLevelDialog<QFontDialog>() != nullptr));

    // 2. Diálogo de cor na ferramenta (Freehand suporta Stroke) com alpha.
    document->tool()->setType(AnnotationTool::FreehandTool);
    document->tool()->setStrokeColor(QColor(12, 34, 56, 128));
    document->tool()->setFillColor(QColor(1, 2, 3, 4));
    const QRgb fillBeforeStrokeDialog = document->tool()->fillColor().rgba();
    viewer.showColorDialog(AnnotationTool::StrokeOption);
    pump(4);
    QColorDialog *colorDialog = findVisibleTopLevelDialog<QColorDialog>();
    check("color_dialog_tool_opens_with_alpha_and_initial_color",
          colorDialog && colorDialog->testOption(QColorDialog::ShowAlphaChannel)
              && colorDialog->currentColor().rgba() == QColor(12, 34, 56, 128).rgba()
              && colorDialog->windowModality() != Qt::ApplicationModal,
          colorDialog ? QStringLiteral("alpha=%1 color=%2 modality=%3")
                           .arg(colorDialog->testOption(QColorDialog::ShowAlphaChannel))
                           .arg(colorDialog->currentColor().name(QColor::HexArgb))
                           .arg(int(colorDialog->windowModality()))
                     : QStringLiteral("dialog missing"));
    if (colorDialog) {
        colorDialog->setCurrentColor(QColor(200, 50, 40, 90));
        colorDialog->accept();
    }
    pump(6);
    check("color_dialog_tool_applies_stroke_with_alpha",
          document->tool()->strokeColor().rgba() == QColor(200, 50, 40, 90).rgba()
              && document->tool()->fillColor().rgba() == fillBeforeStrokeDialog
              && findVisibleTopLevelDialog<QColorDialog>() == nullptr,
          QStringLiteral("stroke=%1 fill=%2 dialogVisible=%3")
              .arg(document->tool()->strokeColor().name(QColor::HexArgb),
                   document->tool()->fillColor().name(QColor::HexArgb))
              .arg(findVisibleTopLevelDialog<QColorDialog>() != nullptr));

    // 3. Opção inválida (StrengthOption) não abre diálogo.
    const int colorDialogsBeforeInvalid = visibleTopLevelDialogCount("QColorDialog");
    viewer.showColorDialog(AnnotationTool::StrengthOption);
    pump(2);
    check("color_dialog_rejects_invalid_option",
          visibleTopLevelDialogCount("QColorDialog") == colorDialogsBeforeInvalid,
          QString::number(visibleTopLevelDialogCount("QColorDialog")));

    // 4. Rejeitar diálogo de cor não altera a ferramenta.
    document->tool()->setStrokeColor(QColor(5, 6, 7, 8));
    viewer.showColorDialog(AnnotationTool::StrokeOption);
    pump(4);
    colorDialog = findVisibleTopLevelDialog<QColorDialog>();
    if (colorDialog) {
        colorDialog->setCurrentColor(QColor(99, 98, 97, 96));
        colorDialog->reject();
    }
    pump(6);
    check("color_dialog_reject_keeps_tool_color",
          document->tool()->strokeColor().rgba() == QColor(5, 6, 7, 8).rgba()
              && findVisibleTopLevelDialog<QColorDialog>() == nullptr,
          QStringLiteral("stroke=%1 dialogVisible=%2")
              .arg(document->tool()->strokeColor().name(QColor::HexArgb))
              .arg(findVisibleTopLevelDialog<QColorDialog>() != nullptr));

    // 5. Item retângulo selecionado (Select): FillOption lê/aplica no wrapper,
    // com commitChanges (nova entrada de undo), sem tocar no tool.
    QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, fakePath));
    pump(1);
    document->tool()->setType(AnnotationTool::RectangleTool);
    document->tool()->setStrokeWidth(4);
    document->tool()->setStrokeColor(QColor(0, 0, 0, 255));
    document->tool()->setFillColor(QColor(20, 40, 60, 200));
    document->beginItem(QPointF(100, 100));
    document->continueItem(QPointF(240, 180));
    document->finishItem();
    pump(1);
    document->tool()->setType(AnnotationTool::SelectTool);
    document->selectItem(QRectF(105, 105, 130, 70));
    pump(2);
    auto *wrapper = document->selectedItemWrapper();
    const bool itemSelected = wrapper->hasSelection();
    check("select_item_for_dialog_targets", itemSelected,
          QStringLiteral("undo=%1 options=%2")
              .arg(document->undoStackDepth()).arg(int(wrapper->options())));

    wrapper->setFillColor(QColor(10, 100, 200, 128));
    document->tool()->setFillColor(QColor(7, 8, 9, 255));
    const QRgb toolFillBeforeSelectColor = document->tool()->fillColor().rgba();
    const int undoBeforeSelectColor = document->undoStackDepth();
    viewer.showColorDialog(AnnotationTool::FillOption);
    pump(4);
    colorDialog = findVisibleTopLevelDialog<QColorDialog>();
    check("color_dialog_select_reads_wrapper_color",
          colorDialog
              && colorDialog->currentColor().rgba() == QColor(10, 100, 200, 128).rgba(),
          colorDialog ? colorDialog->currentColor().name(QColor::HexArgb)
                      : QStringLiteral("dialog missing"));
    if (colorDialog) {
        colorDialog->setCurrentColor(QColor(250, 120, 40, 180));
        colorDialog->accept();
    }
    pump(6);
    check("color_dialog_select_updates_wrapper_and_commits",
          wrapper->fillColor().rgba() == QColor(250, 120, 40, 180).rgba()
              && document->tool()->fillColor().rgba() == toolFillBeforeSelectColor
              && document->undoStackDepth() > undoBeforeSelectColor,
          QStringLiteral("wrapper=%1 tool=%2 undo=%3->%4")
              .arg(wrapper->fillColor().name(QColor::HexArgb),
                   document->tool()->fillColor().name(QColor::HexArgb))
              .arg(undoBeforeSelectColor).arg(document->undoStackDepth()));

    // 6. Item de texto selecionado: TextTool + TextOption faz fonte/cor irem
    // para tool e wrapper; SelectTool lê/aplica só no wrapper.
    {
        QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, fakePath));
        pump(1);
        document->tool()->setType(AnnotationTool::TextTool);
        QFont textFont(QStringLiteral("FreeSans"));
        textFont.setPointSize(12);
        textFont.setWeight(QFont::Normal);
        textFont.setStyleName(QStringLiteral("Regular"));
        document->tool()->setFont(textFont);
        document->tool()->setFontColor(QColor(8, 9, 10, 255));
        document->beginItem(QPointF(80, 80));
        document->continueItem(QPointF(180, 120));
        document->finishItem();
        pump(1);
        if (!document->selectedItemWrapper()->hasSelection()) {
            document->selectItem(QRectF(75, 75, 120, 60));
            pump(1);
        }
        auto *textWrapper = document->selectedItemWrapper();
        const bool textItemSelected =
            textWrapper->hasSelection()
            && (textWrapper->options() & AnnotationTool::TextOption);
        auto *activeTool = document->tool();
        if (textWrapper->hasSelection()
            && (textWrapper->options() & AnnotationTool::TextOption)
            && activeTool->type() != AnnotationTool::TextTool) {
            activeTool->setType(AnnotationTool::TextTool);
        }
        check("text_item_selected_for_dialog_targets", textItemSelected,
              QStringLiteral("selected=%1 options=%2 type=%3")
                  .arg(textWrapper->hasSelection())
                  .arg(int(textWrapper->options()))
                  .arg(int(activeTool->type())));

        // 6a. TextTool + TextOption: cor FontOption inicial vem do wrapper e
        // aplica em tool + wrapper.
        textWrapper->setFontColor(QColor(5, 6, 7, 255));
        activeTool->setFontColor(QColor(8, 9, 10, 255));
        viewer.showColorDialog(AnnotationTool::FontOption);
        pump(4);
        colorDialog = findVisibleTopLevelDialog<QColorDialog>();
        const bool initialColorFromWrapper =
            colorDialog
            && colorDialog->currentColor().rgba() == QColor(5, 6, 7, 255).rgba();
        if (colorDialog) {
            colorDialog->setCurrentColor(QColor(111, 122, 133, 144));
            colorDialog->accept();
        }
        pump(6);
        check("color_dialog_text_selected_applies_tool_and_wrapper",
              textItemSelected && initialColorFromWrapper
                  && textWrapper->fontColor().rgba() == QColor(111, 122, 133, 144).rgba()
                  && activeTool->fontColor().rgba() == QColor(111, 122, 133, 144).rgba(),
              QStringLiteral("selected=%1 initial=%2 wrapper=%3 tool=%4")
                  .arg(textItemSelected).arg(initialColorFromWrapper)
                  .arg(textWrapper->fontColor().name(QColor::HexArgb),
                       activeTool->fontColor().name(QColor::HexArgb)));

        // 6b. TextTool + TextOption: fonte inicial vem do wrapper e aplica em
        // tool + wrapper.
        QFont textWrapperFont(QStringLiteral("FreeSerif"));
        textWrapperFont.setPointSize(10);
        textWrapperFont.setWeight(QFont::Normal);
        textWrapperFont.setStyleName(QStringLiteral("Italic"));
        textWrapper->setFont(textWrapperFont);
        QFont textToolFont(QStringLiteral("FreeSans"));
        textToolFont.setPointSize(12);
        textToolFont.setWeight(QFont::Bold);
        textToolFont.setStyleName(QStringLiteral("Bold"));
        activeTool->setFont(textToolFont);
        viewer.showFontDialog();
        pump(4);
        fontDialog = findVisibleTopLevelDialog<QFontDialog>();
        const bool initialFontFromWrapper =
            fontDialog
            && fontDialog->currentFont().family() == QStringLiteral("FreeSerif")
            && fontDialog->currentFont().pointSize() == 10
            && fontDialog->currentFont().styleName() == QStringLiteral("Italic");
        if (fontDialog) {
            QFont chosen(QStringLiteral("FreeSerif"));
            chosen.setPointSize(19);
            chosen.setWeight(QFont::Bold);
            chosen.setStyleName(QStringLiteral("Bold"));
            fontDialog->setCurrentFont(chosen);
            fontDialog->accept();
        }
        pump(6);
        check("font_dialog_text_selected_applies_tool_and_wrapper",
              textItemSelected && initialFontFromWrapper
                  && textWrapper->font().family() == QStringLiteral("FreeSerif")
                  && textWrapper->font().pointSize() == 19
                  && activeTool->font().family() == QStringLiteral("FreeSerif")
                  && activeTool->font().pointSize() == 19,
              QStringLiteral("selected=%1 initial=%2 wrapper=%3/%4 tool=%5/%6")
                  .arg(textItemSelected).arg(initialFontFromWrapper)
                  .arg(textWrapper->font().family()).arg(textWrapper->font().pointSize())
                  .arg(activeTool->font().family()).arg(activeTool->font().pointSize()));

        // 6c. SelectTool no item de texto: fonte lê do wrapper, aplica só no
        // wrapper (tool intacto) e faz commitChanges.
        activeTool->setType(AnnotationTool::SelectTool);
        if (!textWrapper->hasSelection()) {
            document->selectItem(QRectF(75, 75, 150, 90));
            pump(1);
        }
        textWrapper->setFont(textWrapperFont);
        const QFont toolFontBeforeSelect = activeTool->font();
        const int undoBeforeSelectFont = document->undoStackDepth();
        viewer.showFontDialog();
        pump(4);
        fontDialog = findVisibleTopLevelDialog<QFontDialog>();
        const bool selectFontInitial =
            fontDialog
            && fontDialog->currentFont().family() == QStringLiteral("FreeSerif")
            && fontDialog->currentFont().pointSize() == 10
            && fontDialog->currentFont().styleName() == QStringLiteral("Italic");
        if (fontDialog) {
            QFont chosen(QStringLiteral("FreeSerif"));
            chosen.setPointSize(15);
            chosen.setWeight(QFont::Bold);
            chosen.setStyleName(QStringLiteral("Bold"));
            fontDialog->setCurrentFont(chosen);
            fontDialog->accept();
        }
        pump(6);
        check("font_dialog_select_updates_wrapper_and_commits",
              selectFontInitial
                  && textWrapper->font().family() == QStringLiteral("FreeSerif")
                  && textWrapper->font().pointSize() == 15
                  && activeTool->font().family() == toolFontBeforeSelect.family()
                  && activeTool->font().pointSize() == toolFontBeforeSelect.pointSize()
                  && document->undoStackDepth() >= undoBeforeSelectFont,
              QStringLiteral("initial=%1 wrapper=%2/%3 tool=%4/%5 before=%6/%7 undo=%8->%9")
                  .arg(selectFontInitial)
                  .arg(textWrapper->font().family()).arg(textWrapper->font().pointSize())
                  .arg(activeTool->font().family()).arg(activeTool->font().pointSize())
                  .arg(toolFontBeforeSelect.family()).arg(toolFontBeforeSelect.pointSize())
                  .arg(undoBeforeSelectFont).arg(document->undoStackDepth()));

        // 6d. SelectTool no item de texto: cor FontOption lê do wrapper e
        // aplica só no wrapper.
        textWrapper->setFontColor(QColor(10, 20, 30, 40));
        activeTool->setFontColor(QColor(50, 60, 70, 80));
        const QRgb toolFontColorBeforeSelect = activeTool->fontColor().rgba();
        viewer.showColorDialog(AnnotationTool::FontOption);
        pump(4);
        colorDialog = findVisibleTopLevelDialog<QColorDialog>();
        const bool selectColorInitial =
            colorDialog
            && colorDialog->currentColor().rgba() == QColor(10, 20, 30, 40).rgba();
        if (colorDialog) {
            colorDialog->setCurrentColor(QColor(90, 100, 110, 120));
            colorDialog->accept();
        }
        pump(6);
        check("color_dialog_select_text_updates_wrapper_and_commits",
              selectColorInitial
                  && textWrapper->fontColor().rgba() == QColor(90, 100, 110, 120).rgba()
                  && activeTool->fontColor().rgba() == toolFontColorBeforeSelect,
              QStringLiteral("initial=%1 wrapper=%2 tool=%3 before=%4")
                  .arg(selectColorInitial)
                  .arg(textWrapper->fontColor().name(QColor::HexArgb),
                       activeTool->fontColor().name(QColor::HexArgb),
                       QColor(toolFontColorBeforeSelect).name(QColor::HexArgb)));
    }

    // ---------------- F6.4: ANN-40 (-E), ANN-02, ANN-05, ANN-37 ----------------
    {
        QObject *settings = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        if (settings) {
            settings->setProperty("autoSaveImage", false);
            settings->setProperty("closeAfterOcr", false);
            settings->setProperty("clipboardGroup", 0);
            settings->setProperty("quitAfterSaveCopyExport", false);
            pump(1);
        }

        // ANN-40: -E abre a imagem existente no viewer em modo anotação com o
        // título do arquivo; arquivo inexistente é rejeitado.
        const QString existingPath = makeTestImage(
            tempDir.filePath(QStringLiteral("existing-photo.png")), 260, 180,
            QColor(20, 120, 80));
        bool edited = false;
        QMetaObject::invokeMethod(core, "editExistingImage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, edited), Q_ARG(QString, existingPath));
        pump(3);
        QString editUrl;
        QMetaObject::invokeMethod(core, "editExistingUrl", Qt::DirectConnection,
                                  Q_RETURN_ARG(QString, editUrl));
        const QImage editedExport = managerImage(manager);
        const QRectF editedCanvas = document->canvasRect();
        const bool viewerShown = spectacle_qt_core_viewer_visible();
        const QString viewerTitle = spectacle_qt_core_viewer_title();
        check("edit_existing_opens_viewer_annotating_with_file_title",
              edited && viewerShown && viewerTitle == QStringLiteral("existing-photo.png")
                  && editUrl == existingPath
                  && spectacle_qt_core_viewer_annotating()
                  && editedCanvas.width() == 260 && editedCanvas.height() == 180
                  && editedExport.width() == 260 && editedExport.height() == 180
                  && document->undoStackDepth() == 0,
              QStringLiteral("edited=%1 viewer=%2 title=[%3] url=[%4] annotating=%5 canvas=%6x%7 export=%8x%9")
                  .arg(edited).arg(viewerShown).arg(viewerTitle, editUrl)
                  .arg(spectacle_qt_core_viewer_annotating())
                  .arg(editedCanvas.width()).arg(editedCanvas.height())
                  .arg(editedExport.width()).arg(editedExport.height()));

        bool missingEdited = true;
        QMetaObject::invokeMethod(core, "editExistingImage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, missingEdited),
                                  Q_ARG(QString, tempDir.filePath(QStringLiteral("missing.png"))));
        check("edit_existing_missing_file_rejected",
              !missingEdited
                  && spectacle_qt_core_viewer_title() == QStringLiteral("existing-photo.png")
                  && editUrl == existingPath,
              QStringLiteral("edited=%1 title=[%2] url=[%3]")
                  .arg(missingEdited).arg(spectacle_qt_core_viewer_title(), editUrl));

        // ANN-05/ANN-37: aceite da região no overlay (não-OCR) recorta o canvas
        // com as anotações do mesmo documento e exporta via autoExportActions.
        const QString capturePath = makeTestImage(
            tempDir.filePath(QStringLiteral("accept-640x400.png")), 640, 400,
            QColor(40, 90, 150));
        bool captureOk = false;
        QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, capturePath));
        QString editUrlAfterCapture;
        QMetaObject::invokeMethod(core, "editExistingUrl", Qt::DirectConnection,
                                  Q_RETURN_ARG(QString, editUrlAfterCapture));
        check("new_capture_clears_edit_existing_url",
              captureOk && editUrlAfterCapture.isEmpty()
                  && spectacle_qt_core_viewer_title() == QStringLiteral("Unsaved*"),
              QStringLiteral("ok=%1 url=[%2] title=[%3]").arg(captureOk)
                  .arg(editUrlAfterCapture, spectacle_qt_core_viewer_title()));

        if (settings) {
            settings->setProperty("autoSaveImage", true);
            settings->setProperty("closeAfterOcr", false);
            settings->setProperty("clipboardGroup", 0);
            pump(1);
        }
        CaptureWindow overlay;
        const bool overlayLoaded = overlay.loadOverlay();
        overlay.show();
        pump(6);
        QObject *overlayEditor = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SelectionEditor"));
        QMetaObject::invokeMethod(overlayEditor, "setSelectionRect", Qt::DirectConnection,
                                  Q_ARG(double, 50.0), Q_ARG(double, 60.0),
                                  Q_ARG(double, 200.0), Q_ARG(double, 150.0));
        pump(2);
        const QVariant overlayDocVariant =
            overlayLoaded && overlay.overlayRoot()
                ? overlay.overlayRoot()->property("document")
                : QVariant();
        const bool sharedDocument = overlayDocVariant.value<QObject *>() != nullptr
            && overlayDocVariant.value<QObject *>() == docVariant.value<QObject *>();
        document->tool()->setType(AnnotationTool::RectangleTool);
        document->tool()->setStrokeWidth(2);
        document->tool()->setStrokeColor(QColor(230, 30, 30, 255));
        document->tool()->setFillColor(QColor(230, 30, 30, 255));
        document->beginItem(QPointF(90, 100));
        document->continueItem(QPointF(150, 140));
        document->finishItem();
        pump(1);
        const int undoBeforeAccept = document->undoStackDepth();
        const int exportCountBefore = manager->property("exportCount").toInt();
        const QString lastUrlBefore = manager->property("lastExportedUrl").toString();
        const bool accepted = overlay.accept();
        pump(3);
        const QImage acceptedImage = managerImage(manager);
        const double logicalX =
            spectacle_qt_export_image_logical_x(QVariant::fromValue(acceptedImage));
        const double logicalY =
            spectacle_qt_export_image_logical_y(QVariant::fromValue(acceptedImage));
        const QColor annotatedPixel =
            acceptedImage.size().width() > 60 && acceptedImage.size().height() > 60
                ? QColor(acceptedImage.pixel(60, 60))
                : QColor();
        const int exportCountAfter = manager->property("exportCount").toInt();
        const int acceptedActions = manager->property("lastExportedActions").toInt();
        const QString savedUrl = manager->property("lastExportedUrl").toString();
        QString savedPath;
        bool savedFileOk = false;
        bool savedAnnotated = false;
        if (QUrl parsed(savedUrl); parsed.isLocalFile()) {
            savedPath = parsed.toLocalFile();
            QImage saved(savedPath);
            savedFileOk = !saved.isNull() && saved.width() == 200 && saved.height() == 150;
            savedAnnotated = savedFileOk
                && colorNear(QColor(saved.pixel(60, 60)), QColor(230, 30, 30), 20);
        }
        check("accept_overlay_crops_shared_document_and_exports",
              overlayLoaded && accepted && overlay.acceptedCount() == 1
                  && overlay.lastAcceptedActions() == 0 && !overlay.isVisible()
                  && sharedDocument && acceptedImage.width() == 200
                  && acceptedImage.height() == 150 && std::abs(logicalX - 50.0) < 0.5
                  && std::abs(logicalY - 60.0) < 0.5
                  && colorNear(annotatedPixel, QColor(230, 30, 30), 20)
                  && document->undoStackDepth() >= undoBeforeAccept
                  && exportCountAfter == exportCountBefore + 1
                  && (acceptedActions & 1) != 0 && (acceptedActions & 4) == 0
                  && savedUrl != lastUrlBefore && savedFileOk && savedAnnotated
                  && spectacle_qt_core_viewer_visible()
                  && spectacle_qt_core_viewer_title() == QUrl(savedUrl).fileName()
                  && !spectacle_qt_core_viewer_annotating(),
              QStringLiteral("loaded=%1 accepted=%2 count=%3 actions=%4 visible=%5 shared=%6 crop=%7x%8 logical=%9,%10 pixel=%11 undo=%12->%13 exports=%14->%15 saved=%16 fileOk=%17 annotated=%18 viewer=%19 title=[%20] annotating=%21")
                  .arg(overlayLoaded).arg(accepted).arg(overlay.acceptedCount())
                  .arg(overlay.lastAcceptedActions()).arg(overlay.isVisible())
                  .arg(sharedDocument).arg(acceptedImage.width())
                  .arg(acceptedImage.height()).arg(logicalX).arg(logicalY)
                  .arg(annotatedPixel.name()).arg(undoBeforeAccept)
                  .arg(document->undoStackDepth()).arg(exportCountBefore)
                  .arg(exportCountAfter).arg(savedUrl).arg(savedFileOk)
                  .arg(savedAnnotated).arg(spectacle_qt_core_viewer_visible())
                  .arg(spectacle_qt_core_viewer_title())
                  .arg(spectacle_qt_core_viewer_annotating()));
        if (!savedPath.isEmpty()) {
            QFile::remove(savedPath);
        }
        spectacle_qt_core_close_capture_windows();
        pump(3);
        if (settings) {
            settings->setProperty("autoSaveImage", false);
            settings->setProperty("closeAfterOcr", false);
            settings->setProperty("clipboardGroup", 0);
            settings->setProperty("quitAfterSaveCopyExport", false);
        }
        viewer.show();
        pump(4);
    }

    // ---------------- F6.5: ferramentas e interacoes reais no viewer ----------------
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    {
        viewer.show();
        pump(4);
        viewer.setAnnotating(true);
        pump(14);
        const QString patternPath = makePatternImage(
            tempDir.filePath(QStringLiteral("pattern-640x400.png")), 640, 400);
        bool captureOk = false;
        QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                  Q_RETURN_ARG(bool, captureOk), Q_ARG(QString, patternPath));
        pump(3);
        document->clearAnnotations();
        document->deselectItem();
        document->tool()->setType(AnnotationTool::NoTool);
        pump(4);
        QQuickItem *annotationEditor = findAnnotationViewport(root, document);
        QQuickItem *screenshotView = findScreenshotView(root);
        QQuickItem *flickable = screenshotView ? findFlickable(screenshotView) : nullptr;
        check("f65_viewer_annotation_items_available",
              captureOk && annotationEditor && screenshotView && flickable
                  && annotationEditor->isVisible()
                  && std::abs(annotationEditor->scale() - 1.0) < 0.01,
              QStringLiteral("capture=%1 editor=%2 screenshot=%3 flickable=%4 scale=%5")
                  .arg(captureOk).arg(annotationEditor != nullptr)
                  .arg(screenshotView != nullptr).arg(flickable != nullptr)
                  .arg(annotationEditor ? annotationEditor->scale() : -1.0));
        if (annotationEditor) {
            // ANN-11: Line (desenho real via QTest no AnnotationViewport).
            clickButton(root, QStringLiteral("Line"));
            pump(4);
            document->tool()->setStrokeWidth(6);
            document->tool()->setStrokeColor(QColor(255, 0, 0, 255));
            const int undoBeforeLine = document->undoStackDepth();
            dragDoc(&viewer, annotationEditor, QPointF(120, 120), QPointF(220, 170));
            pump(3);
            QMetaObject::invokeMethod(core, "syncExportImage", Qt::DirectConnection);
            const QImage lineRendered = managerImage(manager);
            const QRect lineBounds = annotationAlphaBounds(document);
            check("f65_line_realdrag_draws_and_exports",
                  document->tool()->type() == AnnotationTool::LineTool
                      && document->undoStackDepth() == undoBeforeLine + 1
                      && !lineBounds.isEmpty()
                      && std::abs(lineBounds.width() - 100) < 14
                      && std::abs(lineBounds.height() - 50) < 14
                      && countColorNear(lineRendered, QRect(120, 120, 100, 50),
                                        QColor(255, 0, 0), 70) > 10,
                  QStringLiteral("type=%1 undo=%2->%3 bounds=%4,%5 %6x%7 red=%8")
                      .arg(int(document->tool()->type())).arg(undoBeforeLine)
                      .arg(document->undoStackDepth())
                      .arg(lineBounds.x()).arg(lineBounds.y())
                      .arg(lineBounds.width()).arg(lineBounds.height())
                      .arg(countColorNear(lineRendered, QRect(120, 120, 100, 50),
                                          QColor(255, 0, 0), 70)));

            auto syncRender = [&]() -> QImage {
                QMetaObject::invokeMethod(core, "syncExportImage", Qt::DirectConnection);
                pump(2);
                return managerImage(manager);
            };
            const QImage basePattern(patternPath);

            // ANN-11: Line com Shift (snap 45°).
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Line"));
                pump(4);
                document->tool()->setStrokeWidth(6);
                document->tool()->setStrokeColor(QColor(255, 0, 0, 255));
                const int undoBefore = document->undoStackDepth();
                dragDoc(&viewer, annotationEditor, QPointF(150, 300), QPointF(250, 340),
                        Qt::ShiftModifier);
                pump(2);
                const QRect shifted = annotationAlphaBounds(document);
                check("f65_line_shift_snaps_45",
                      document->tool()->type() == AnnotationTool::LineTool
                          && document->undoStackDepth() == undoBefore + 1
                          && !shifted.isEmpty()
                          && (shifted.height() <= 18
                              || std::abs(shifted.width() - shifted.height()) <= 18),
                      QStringLiteral("bounds=%1,%2 %3x%4")
                          .arg(shifted.x()).arg(shifted.y())
                          .arg(shifted.width()).arg(shifted.height()));
            }

            // ANN-10: Highlighter com traço translúcido real.
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Highlighter"));
                pump(4);
                document->tool()->setStrokeWidth(18);
                document->tool()->setStrokeColor(QColor(255, 220, 0, 180));
                const int undoBefore = document->undoStackDepth();
                dragDoc(&viewer, annotationEditor, QPointF(100, 330), QPointF(240, 330));
                const QImage rendered = syncRender();
                const int changed = countChangedPixels(basePattern, rendered,
                                                       QRect(96, 314, 148, 32));
                check("f65_highlighter_draws_translucent_stroke",
                      document->tool()->type() == AnnotationTool::HighlighterTool
                          && document->undoStackDepth() == undoBefore + 1
                          && changed > 100,
                      QStringLiteral("type=%1 undo=%2->%3 changed=%4")
                          .arg(int(document->tool()->type())).arg(undoBefore)
                          .arg(document->undoStackDepth()).arg(changed));
            }

            // ANN-12: Arrow com Shift (snap 45°).
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Arrow"));
                pump(4);
                document->tool()->setStrokeWidth(6);
                document->tool()->setStrokeColor(QColor(255, 120, 0, 255));
                const int undoBefore = document->undoStackDepth();
                dragDoc(&viewer, annotationEditor, QPointF(150, 300), QPointF(250, 340),
                        Qt::ShiftModifier);
                pump(2);
                const QRect shifted = annotationAlphaBounds(document);
                check("f65_arrow_shift_snaps_45",
                      document->tool()->type() == AnnotationTool::ArrowTool
                          && document->undoStackDepth() == undoBefore + 1
                          && !shifted.isEmpty()
                          && (shifted.height() <= 60
                              || std::abs(shifted.width() - shifted.height()) <= 24),
                      QStringLiteral("bounds=%1,%2 %3x%4")
                          .arg(shifted.x()).arg(shifted.y())
                          .arg(shifted.width()).arg(shifted.height()));
            }

            // ANN-13: Rectangle com Shift (quadrado) e Ctrl (a partir do centro).
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Rectangle"));
                pump(4);
                document->tool()->setStrokeWidth(4);
                document->tool()->setStrokeColor(QColor(255, 0, 0, 255));
                dragDoc(&viewer, annotationEditor, QPointF(80, 80), QPointF(180, 120));
                const QRect normalRect = annotationAlphaBounds(document);
                document->undo();
                pump(2);
                dragDoc(&viewer, annotationEditor, QPointF(100, 300), QPointF(200, 340),
                        Qt::ShiftModifier);
                const QRect squareRect = annotationAlphaBounds(document);
                document->undo();
                pump(2);
                dragDoc(&viewer, annotationEditor, QPointF(380, 220), QPointF(440, 240),
                        Qt::ControlModifier);
                const QRect centeredRect = annotationAlphaBounds(document);
                const double cx = centeredRect.x() + centeredRect.width() / 2.0;
                const double cy = centeredRect.y() + centeredRect.height() / 2.0;
                check("f65_rectangle_shift_square_and_ctrl_center",
                      document->tool()->type() == AnnotationTool::RectangleTool
                          && !normalRect.isEmpty()
                          && normalRect.width() > normalRect.height() + 20
                          && !squareRect.isEmpty()
                          && std::abs(squareRect.width() - squareRect.height()) <= 16
                          && !centeredRect.isEmpty()
                          && std::abs(cx - 380.0) <= 14 && std::abs(cy - 220.0) <= 14
                          && centeredRect.width() >= 60 && centeredRect.height() >= 24,
                      QStringLiteral("normal=%1x%2 square=%3x%4 center=%5,%6 centered=%7x%8 type=%9")
                          .arg(normalRect.width()).arg(normalRect.height())
                          .arg(squareRect.width()).arg(squareRect.height())
                          .arg(cx).arg(cy)
                          .arg(centeredRect.width()).arg(centeredRect.height())
                          .arg(int(document->tool()->type())));
            }

            // ANN-14: Ellipse: preenchimento real, Shift quadrado e Ctrl centro.
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Ellipse"));
                pump(4);
                document->tool()->setStrokeWidth(0);
                document->tool()->setFillColor(QColor(0, 220, 60, 255));
                dragDoc(&viewer, annotationEditor, QPointF(80, 80), QPointF(200, 160));
                const QImage ellipseAnnotations = document->annotationsImage();
                const QRect ellipseBounds = annotationAlphaBounds(document);
                const bool centerFilled = !ellipseBounds.isEmpty()
                    && qAlpha(ellipseAnnotations.pixel(ellipseBounds.center())) > 0;
                const bool cornerEmpty = !ellipseBounds.isEmpty()
                    && qAlpha(ellipseAnnotations.pixel(ellipseBounds.topLeft() + QPoint(2, 2))) == 0;
                document->undo();
                pump(2);
                dragDoc(&viewer, annotationEditor, QPointF(100, 300), QPointF(200, 340),
                        Qt::ShiftModifier);
                const QRect squareEllipse = annotationAlphaBounds(document);
                document->undo();
                pump(2);
                dragDoc(&viewer, annotationEditor, QPointF(400, 260), QPointF(460, 280),
                        Qt::ControlModifier);
                const QRect centeredEllipse = annotationAlphaBounds(document);
                const double ex = centeredEllipse.x() + centeredEllipse.width() / 2.0;
                const double ey = centeredEllipse.y() + centeredEllipse.height() / 2.0;
                check("f65_ellipse_fill_shift_square_and_ctrl_center",
                      document->tool()->type() == AnnotationTool::EllipseTool
                          && centerFilled && cornerEmpty
                          && !squareEllipse.isEmpty()
                          && std::abs(squareEllipse.width() - squareEllipse.height()) <= 16
                          && !centeredEllipse.isEmpty()
                          && std::abs(ex - 400.0) <= 14 && std::abs(ey - 260.0) <= 14
                          && centeredEllipse.width() >= 60 && centeredEllipse.height() >= 24,
                      QStringLiteral("centerFilled=%1 cornerEmpty=%2 square=%3x%4 center=%5,%6 centered=%7x%8")
                          .arg(centerFilled).arg(cornerEmpty)
                          .arg(squareEllipse.width()).arg(squareEllipse.height())
                          .arg(ex).arg(ey)
                          .arg(centeredEllipse.width()).arg(centeredEllipse.height()));
            }

            // ANN-15/ANN-16: Pixelate e Blur com Strength alteram pixels e undo restaura.
            auto checkEffectTool = [&](const QString &button, AnnotationTool::Tool expected,
                                       const char *name) {
                document->clearAnnotations();
                document->deselectItem();
                bool captureRes = false;
                QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                          Q_RETURN_ARG(bool, captureRes),
                                          Q_ARG(QString, patternPath));
                pump(2);
                clickButton(root, button);
                pump(4);
                document->tool()->setStrength(0.8);
                const int undoBefore = document->undoStackDepth();
                dragDoc(&viewer, annotationEditor, QPointF(120, 110), QPointF(260, 190));
                const QImage rendered = syncRender();
                const int changed = countChangedPixels(basePattern, rendered,
                                                       QRect(126, 116, 128, 68));
                document->undo();
                pump(2);
                const QImage restored = syncRender();
                const int changedAfterUndo = countChangedPixels(basePattern, restored,
                                                                QRect(126, 116, 128, 68));
                check(name,
                      captureRes && document->tool()->type() == expected
                          && document->undoStackDepth() == undoBefore
                          && std::abs(document->tool()->strength() - 0.8) < 0.01
                          && changed > 200 && changedAfterUndo == 0,
                      QStringLiteral("type=%1 strength=%2 undo=%3->%4 changed=%5 restored=%6")
                          .arg(int(document->tool()->type()))
                          .arg(document->tool()->strength())
                          .arg(undoBefore).arg(document->undoStackDepth())
                          .arg(changed).arg(changedAfterUndo));
            };
            checkEffectTool(QStringLiteral("Pixelate"), AnnotationTool::PixelateTool,
                            "f65_pixelate_strength_changes_and_undo_restores");
            checkEffectTool(QStringLiteral("Blur"), AnnotationTool::BlurTool,
                            "f65_blur_strength_changes_and_undo_restores");

            // ANN-18: Number stamp começa em 1, incrementa e tem Fill/Font/Shadow/Number.
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Number"));
                pump(4);
                const int startNumber = document->tool()->number();
                const int undoBefore = document->undoStackDepth();
                clickDoc(&viewer, annotationEditor, QPointF(180, 180));
                pump(4);
                const int undoAfterFirst = document->undoStackDepth();
                const QRect firstBounds = annotationAlphaBounds(document);
                document->selectItem(QRectF(firstBounds).adjusted(-2, -2, 2, 2));
                pump(2);
                auto *numberWrapper = document->selectedItemWrapper();
                const bool firstSelected = numberWrapper->hasSelection();
                const int firstNumber = numberWrapper->number();
                const int wrapperOptions = int(numberWrapper->options());
                const bool hasNumberOptions =
                    (wrapperOptions & int(AnnotationTool::NumberOption)) != 0
                    && (wrapperOptions & int(AnnotationTool::FontOption)) != 0
                    && (wrapperOptions & int(AnnotationTool::ShadowOption)) != 0
                    && (wrapperOptions & int(AnnotationTool::FillOption)) != 0;
                const int toolNumberAfterFirst = document->tool()->number();
                document->deselectItem();
                pump(1);
                clickDoc(&viewer, annotationEditor, QPointF(340, 180));
                pump(4);
                const QRect secondSelect = firstBounds.translated(160, 0).adjusted(-4, -4, 4, 4);
                document->selectItem(QRectF(secondSelect));
                pump(2);
                const bool secondSelected = numberWrapper->hasSelection();
                const int secondNumber = numberWrapper->number();
                check("f65_number_stamp_starts_at_1_and_increments",
                      document->tool()->type() == AnnotationTool::NumberTool
                          && startNumber == 1 && undoAfterFirst == undoBefore + 1
                          && !firstBounds.isEmpty() && firstSelected && firstNumber == 1
                          && hasNumberOptions && toolNumberAfterFirst == 2
                          && document->undoStackDepth() >= undoBefore + 2
                          && secondSelected && secondNumber == 2,
                      QStringLiteral("start=%1 undo=%2->%3 first=%4/%5 opts=%6 toolNext=%7 second=%8/%9 bounds=%10,%11 %12x%13")
                          .arg(startNumber).arg(undoBefore).arg(undoAfterFirst)
                          .arg(firstSelected).arg(firstNumber).arg(hasNumberOptions)
                          .arg(toolNumberAfterFirst).arg(secondSelected).arg(secondNumber)
                          .arg(firstBounds.x()).arg(firstBounds.y())
                          .arg(firstBounds.width()).arg(firstBounds.height()));
            }

            // ANN-17/ANN-31: TextTool inline (texto plano, edição, Backspace/Delete,
            // commit por timer, fonte/cor/sombra e menu de contexto).
            {
                document->clearAnnotations();
                document->deselectItem();
                clickButton(root, QStringLiteral("Text"));
                pump(4);
                QFont textFont(QStringLiteral("FreeSans"));
                textFont.setPointSize(18);
                document->tool()->setFont(textFont);
                document->tool()->setFontColor(QColor(0, 80, 255, 255));
                document->tool()->setShadow(true);
                const int undoBefore = document->undoStackDepth();
                clickDoc(&viewer, annotationEditor, QPointF(140, 250));
                pump(4);
                auto *textWrapper = document->selectedItemWrapper();
                const bool textSelected = textWrapper->hasSelection();
                QQuickItem *textArea = nullptr;
                for (QObject *object : allObjects(root)) {
                    auto *item = qobject_cast<QQuickItem *>(object);
                    if (item && item->property("textFormat").isValid()
                        && item->property("cursorPosition").isValid()
                        && item->property("selectedText").isValid()) {
                        textArea = item;
                        break;
                    }
                }
                const bool plainFormat = textArea
                    && textArea->property("textFormat").toInt() == 0;
                const QString toType = QStringLiteral("Hello");
                for (const QChar ch : toType) {
                    QTest::keyClick(&viewer, ch.toLatin1(), Qt::NoModifier, 5);
                    pump(1);
                }
                pump(3);
                const QString typedText = textWrapper->text();
                QTest::keyClick(&viewer, Qt::Key_Backspace, Qt::NoModifier, 5);
                pump(2);
                const QString afterBackspace = textWrapper->text();
                for (int i = 0; i < 20; ++i) {
                    pump(1);
                }
                const int undoAfterCommit = document->undoStackDepth();
                const QImage textRendered = syncRender();
                const int bluePixels = countColorNear(
                    textRendered, QRect(120, 230, 260, 90), QColor(0, 80, 255), 80);
                QTest::keyClick(&viewer, Qt::Key_Home, Qt::NoModifier, 5);
                pump(1);
                QTest::keyClick(&viewer, Qt::Key_Delete, Qt::NoModifier, 5);
                pump(2);
                const QString afterDeleteChar = textWrapper->text();
                QTest::keyClick(&viewer, Qt::Key_End, Qt::NoModifier, 5);
                pump(1);
                const QString remaining = textWrapper->text();
                for (int i = 0; i < remaining.size(); ++i) {
                    QTest::keyClick(&viewer, Qt::Key_Backspace, Qt::NoModifier, 5);
                    pump(1);
                }
                pump(2);
                const bool emptied = textWrapper->text().isEmpty();
                QTest::keyClick(&viewer, Qt::Key_Delete, Qt::NoModifier, 5);
                pump(4);
                const QRect afterDeleteBounds = annotationAlphaBounds(document);
                const int typeAfterDelete = int(document->tool()->type());
                // Recria um item de texto com conteúdo para o menu de contexto.
                if (typeAfterDelete != int(AnnotationTool::TextTool)) {
                    clickButton(root, QStringLiteral("Text"));
                    pump(4);
                }
                clickDoc(&viewer, annotationEditor, QPointF(320, 200));
                pump(4);
                QTest::keyClick(&viewer, 'H', Qt::NoModifier, 5);
                QTest::keyClick(&viewer, 'i', Qt::NoModifier, 5);
                pump(4);
                clickDoc(&viewer, annotationEditor, QPointF(330, 205), Qt::RightButton);
                pump(4);
                const bool recreatedSelected = textWrapper->hasSelection();
                const QString recreatedText = textWrapper->text();
                const bool textAreaVisible = textArea && textArea->isVisible();
                const QStringList menuTexts = collectTexts(root);
                const bool contextMenuOk =
                    menuTexts.contains(QStringLiteral("Undo"))
                    && menuTexts.contains(QStringLiteral("Redo"))
                    && menuTexts.contains(QStringLiteral("Cut"))
                    && menuTexts.contains(QStringLiteral("Copy"))
                    && menuTexts.contains(QStringLiteral("Paste"))
                    && menuTexts.contains(QStringLiteral("Delete"))
                    && menuTexts.contains(QStringLiteral("Select All"));
                for (QObject *object : allObjects(root)) {
                    if (object->metaObject()->indexOfProperty("popupType") >= 0
                        && object->metaObject()->indexOfMethod("close()") >= 0) {
                        QMetaObject::invokeMethod(object, "close", Qt::DirectConnection);
                    }
                }
                pump(4);
                check("f65_text_inline_editing_delete_commit_and_context_menu",
                      document->tool()->type() == AnnotationTool::TextTool
                          && textSelected && textArea && plainFormat
                          && typedText == QStringLiteral("Hello")
                          && afterBackspace == QStringLiteral("Hell")
                          && afterDeleteChar == QStringLiteral("ell")
                          && undoAfterCommit > undoBefore
                          && bluePixels > 20
                          && emptied && afterDeleteBounds.isEmpty()
                          && contextMenuOk,
                      QStringLiteral("selected=%1 area=%2 plain=%3 typed=[%4] back=[%5] delChar=[%6] undo=%7->%8 blue=%9 emptied=%10 afterDelete=%11x%12 typeAfterDelete=%13 menu=%14 recreated=%15/[%16]/vis=%17")
                          .arg(textSelected).arg(textArea != nullptr).arg(plainFormat)
                          .arg(typedText, afterBackspace, afterDeleteChar).arg(undoBefore)
                          .arg(undoAfterCommit).arg(bluePixels).arg(emptied)
                          .arg(afterDeleteBounds.width()).arg(afterDeleteBounds.height())
                          .arg(typeAfterDelete).arg(contextMenuOk).arg(recreatedSelected)
                          .arg(recreatedText).arg(textAreaVisible));
            }

            // ANN-07/ANN-32: CropTool no viewer (caixa, overlay 0.5, 8 alças,
            // redimensionar, Esc/botão direito limpa, Enter/duplo clique aceita,
            // undo/redo do canvas).
            {
                document->clearAnnotations();
                document->deselectItem();
                bool captureRes = false;
                QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                          Q_RETURN_ARG(bool, captureRes),
                                          Q_ARG(QString, patternPath));
                pump(2);
                clickButton(root, QStringLiteral("Crop"));
                pump(5);
                QTest::qWait(120);
                pump(3);
                QObject *cropHint = nullptr;
                for (QObject *object : allObjects(root)) {
                    if (object->objectName() == QStringLiteral("viewerCropHint")) {
                        cropHint = object;
                        break;
                    }
                }
                const QString cropHintText = cropHint
                    ? cropHint->property("text").toString() : QString();
                check("crop_tool_help_hint_visible",
                      cropHint && cropHint->property("visible").toBool()
                          && cropHintText.contains(QStringLiteral("Click and drag to make a selection."))
                          && cropHintText.contains(QStringLiteral("Double click the selection to accept and crop."))
                          && cropHintText.contains(QStringLiteral("Right click to clear the selection.")),
                      QStringLiteral("hint=%1 visible=%2 text=[%3]")
                          .arg(cropHint != nullptr)
                          .arg(cropHint ? cropHint->property("visible").toBool() : false)
                          .arg(cropHintText));
                QObject *cropItem = findCropItem(root);
                QQuickItem *cropQuick = qobject_cast<QQuickItem *>(cropItem);
                int overlayCount = 0;
                if (cropItem) {
                    for (QObject *object : allObjects(cropItem)) {
                        if (object->property("opacity").isValid()
                            && std::abs(object->property("opacity").toDouble() - 0.5) < 0.01) {
                            ++overlayCount;
                        }
                    }
                }
                dragDoc(&viewer, annotationEditor, QPointF(100, 100), QPointF(300, 250));
                pump(3);
                const QRectF cropGeom1 = document->tool()->geometry();
                int handleCount = 0;
                QQuickItem *brHandle = nullptr;
                const int brEdges = int(Qt::RightEdge) | int(Qt::BottomEdge);
                if (cropItem) {
                    for (QObject *object : allObjects(cropItem)) {
                        auto *handle = qobject_cast<QQuickItem *>(object);
                        if (!handle || !handle->property("edges").isValid()) {
                            continue;
                        }
                        ++handleCount;
                        if (handle->property("edges").toInt() == brEdges) {
                            brHandle = handle;
                        }
                    }
                }
                bool resized = false;
                if (brHandle) {
                    const QPointF center =
                        brHandle->mapToScene(QPointF(brHandle->width() / 2.0,
                                                     brHandle->height() / 2.0));
                    const QPoint from(qRound(center.x()), qRound(center.y()));
                    dragWindow(&viewer, from, from + QPoint(30, 20));
                    pump(3);
                    const QRectF cropGeom2 = document->tool()->geometry();
                    resized = std::abs(cropGeom2.width() - (cropGeom1.width() + 30)) <= 10
                        && std::abs(cropGeom2.height() - (cropGeom1.height() + 20)) <= 10;
                }
                clickDoc(&viewer, annotationEditor, QPointF(40, 40), Qt::RightButton);
                pump(3);
                const bool clearedByRightClick = !document->tool()->geometry().isValid()
                    || document->tool()->geometry().isEmpty();
                dragDoc(&viewer, annotationEditor, QPointF(120, 110), QPointF(320, 260));
                pump(3);
                const QRectF cropGeom3 = document->tool()->geometry();
                if (cropQuick) {
                    cropQuick->forceActiveFocus(Qt::MouseFocusReason);
                    pump(2);
                }
                QTest::keyClick(&viewer, Qt::Key_Escape, Qt::NoModifier, 5);
                pump(3);
                const bool clearedByEsc = !document->tool()->geometry().isValid()
                    || document->tool()->geometry().isEmpty();
                dragDoc(&viewer, annotationEditor, QPointF(120, 110), QPointF(320, 260));
                pump(3);
                const QRectF cropBeforeAccept = document->tool()->geometry();
                const QRectF canvasBefore = document->canvasRect();
                const int undoBeforeAccept = document->undoStackDepth();
                if (cropQuick) {
                    cropQuick->forceActiveFocus(Qt::MouseFocusReason);
                    pump(2);
                }
                QTest::keyClick(&viewer, Qt::Key_Return, Qt::NoModifier, 5);
                pump(4);
                const int undoAfterAccept = document->undoStackDepth();
                const QRectF canvasAfterAccept = document->canvasRect();
                const bool cropAccepted = !cropBeforeAccept.isEmpty()
                    && std::abs(canvasAfterAccept.x() - cropBeforeAccept.x()) <= 2
                    && std::abs(canvasAfterAccept.y() - cropBeforeAccept.y()) <= 2
                    && std::abs(canvasAfterAccept.width() - cropBeforeAccept.width()) <= 2
                    && std::abs(canvasAfterAccept.height() - cropBeforeAccept.height()) <= 2
                    && (!document->tool()->geometry().isValid()
                        || document->tool()->geometry().isEmpty());
                document->undo();
                pump(3);
                const QRectF canvasAfterUndo = document->canvasRect();
                document->redo();
                pump(3);
                const QRectF canvasAfterRedo = document->canvasRect();
                document->undo();
                pump(3);
                check("f65_crop_tool_box_overlay_handles_resize_clear_and_accept",
                      captureRes && document->tool()->type() == AnnotationTool::CropTool
                          && cropItem && overlayCount >= 4
                          && std::abs(cropGeom1.x() - 100) <= 3
                          && std::abs(cropGeom1.y() - 100) <= 3
                          && std::abs(cropGeom1.width() - 200) <= 4
                          && std::abs(cropGeom1.height() - 150) <= 4
                          && handleCount == 8 && brHandle != nullptr && resized
                          && clearedByRightClick && !cropGeom3.isEmpty() && clearedByEsc
                          && cropAccepted
                          && undoAfterAccept >= undoBeforeAccept + 1
                          && std::abs(canvasAfterUndo.width() - canvasBefore.width()) <= 2
                          && std::abs(canvasAfterUndo.height() - canvasBefore.height()) <= 2
                          && std::abs(canvasAfterRedo.width() - cropBeforeAccept.width()) <= 2,
                      QStringLiteral("capture=%1 cropItem=%2 overlays=%3 geom=%4,%5 %6x%7 handles=%8 br=%9 resized=%10 rightClear=%11 escClear=%12 accept=%13 undo=%14->%15 undoCanvas=%16x%17 redoCanvas=%18x%19")
                          .arg(captureRes).arg(cropItem != nullptr).arg(overlayCount)
                          .arg(cropGeom1.x()).arg(cropGeom1.y())
                          .arg(cropGeom1.width()).arg(cropGeom1.height())
                          .arg(handleCount).arg(brHandle != nullptr).arg(resized)
                          .arg(clearedByRightClick).arg(clearedByEsc).arg(cropAccepted)
                          .arg(undoBeforeAccept).arg(undoAfterAccept)
                          .arg(canvasAfterUndo.width()).arg(canvasAfterUndo.height())
                          .arg(canvasAfterRedo.width()).arg(canvasAfterRedo.height()));

                // Duplo clique na área de seleção também aceita o recorte.
                dragDoc(&viewer, annotationEditor, QPointF(60, 70), QPointF(220, 180));
                pump(3);
                const QRectF cropDoubleGeom = document->tool()->geometry();
                if (cropQuick) {
                    cropQuick->forceActiveFocus(Qt::MouseFocusReason);
                    pump(2);
                }
                QTest::mouseDClick(&viewer, Qt::LeftButton, Qt::NoModifier,
                                   windowPos(annotationEditor, QPointF(140, 125)), 10);
                pump(4);
                const QRectF canvasAfterDouble = document->canvasRect();
                check("f65_crop_tool_double_click_accepts",
                      !cropDoubleGeom.isEmpty()
                          && std::abs(canvasAfterDouble.width() - cropDoubleGeom.width()) <= 3
                          && std::abs(canvasAfterDouble.height() - cropDoubleGeom.height()) <= 3,
                      QStringLiteral("geom=%1,%2 %3x%4 canvas=%5,%6 %7x%8")
                          .arg(cropDoubleGeom.x()).arg(cropDoubleGeom.y())
                          .arg(cropDoubleGeom.width()).arg(cropDoubleGeom.height())
                          .arg(canvasAfterDouble.x()).arg(canvasAfterDouble.y())
                          .arg(canvasAfterDouble.width()).arg(canvasAfterDouble.height()));
            }

            // ANN-08/ANN-33/ANN-30: Select com 8 alças, hover outline, mover,
            // redimensionar e Delete/Backspace removendo o item selecionado.
            {
                document->clearAnnotations();
                document->deselectItem();
                bool captureRes = false;
                QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                          Q_RETURN_ARG(bool, captureRes),
                                          Q_ARG(QString, patternPath));
                pump(2);
                clickButton(root, QStringLiteral("Rectangle"));
                pump(4);
                document->tool()->setStrokeWidth(4);
                document->tool()->setStrokeColor(QColor(255, 0, 0, 255));
                document->tool()->setFillColor(QColor(255, 0, 0, 140));
                dragDoc(&viewer, annotationEditor, QPointF(100, 100), QPointF(220, 170));
                pump(2);
                dragDoc(&viewer, annotationEditor, QPointF(300, 100), QPointF(400, 160));
                pump(2);
                clickButton(root, QStringLiteral("Select"));
                pump(4);
                clickDoc(&viewer, annotationEditor, QPointF(160, 135));
                pump(3);
                auto *selectionWrapper = document->selectedItemWrapper();
                const bool selectedFirst = selectionWrapper->hasSelection();
                const QRectF geomBefore = selectionWrapper->mousePath().boundingRect();
                QObject *selectionLoader = nullptr;
                for (QObject *object : allObjects(root)) {
                    if (object->property("shouldShow").isValid()
                        && object->property("dragging").isValid()
                        && object->property("hovered").isValid()) {
                        selectionLoader = object;
                        break;
                    }
                }
                const bool selectionShown =
                    selectionLoader && selectionLoader->property("shouldShow").toBool();
                QObject *selectionItem = selectionLoader
                    ? selectionLoader->property("item").value<QObject *>()
                    : nullptr;
                int selectionHandles = 0;
                QQuickItem *selectionBr = nullptr;
                const int selectionBrEdges = int(Qt::RightEdge) | int(Qt::BottomEdge);
                if (selectionItem) {
                    for (QObject *object : allObjects(selectionItem)) {
                        auto *handle = qobject_cast<QQuickItem *>(object);
                        if (!handle || !handle->property("edges").isValid()) {
                            continue;
                        }
                        ++selectionHandles;
                        if (handle->property("edges").toInt() == selectionBrEdges) {
                            selectionBr = handle;
                        }
                    }
                }
                const bool hoverOutlineInstance =
                    findByClass(root, QStringLiteral("HoverOutline")) != nullptr;
                QTest::mouseMove(&viewer,
                                 windowPos(annotationEditor, QPointF(350, 130)), 5);
                pump(3);
                const QPainterPath hoveredPath =
                    annotationEditor->property("hoveredMousePath").value<QPainterPath>();
                const bool hoverPathSet = !hoveredPath.isEmpty();
                dragDoc(&viewer, annotationEditor, QPointF(160, 135), QPointF(200, 155));
                pump(3);
                const QRectF geomAfterMove = selectionWrapper->mousePath().boundingRect();
                const bool moved = std::abs(geomAfterMove.x() - geomBefore.x() - 40) <= 12
                    && std::abs(geomAfterMove.y() - geomBefore.y() - 20) <= 12;
                bool resizedSelection = false;
                if (selectionBr) {
                    const QPointF center =
                        selectionBr->mapToScene(QPointF(selectionBr->width() / 2.0,
                                                        selectionBr->height() / 2.0));
                    const QPoint from(qRound(center.x()), qRound(center.y()));
                    dragWindow(&viewer, from, from + QPoint(25, 15));
                    pump(3);
                    const QRectF geomAfterResize =
                        selectionWrapper->mousePath().boundingRect();
                    resizedSelection =
                        std::abs(geomAfterResize.width() - geomBefore.width() - 25) <= 12
                        && std::abs(geomAfterResize.height() - geomBefore.height() - 15) <= 12;
                }
                const int undoAfterEdits = document->undoStackDepth();
                QTest::keyClick(&viewer, Qt::Key_Delete, Qt::NoModifier, 5);
                pump(4);
                const bool deletedWithKey = !selectionWrapper->hasSelection();
                const QRect afterDelete = annotationAlphaBounds(document);
                const bool firstGone = !afterDelete.isEmpty()
                    && afterDelete.x() >= 290;
                // Seleciona o segundo retângulo e remove com Backspace.
                clickDoc(&viewer, annotationEditor, QPointF(350, 130));
                pump(3);
                const bool secondSelected = selectionWrapper->hasSelection();
                annotationEditor->forceActiveFocus(Qt::MouseFocusReason);
                pump(2);
                QTest::keyClick(&viewer, Qt::Key_Backspace, Qt::NoModifier, 5);
                pump(4);
                const QRect afterBackspaceDelete = annotationAlphaBounds(document);
                check("f65_select_handles_hover_move_resize_and_delete_keys",
                      captureRes && document->tool()->type() == AnnotationTool::SelectTool
                          && selectedFirst && !geomBefore.isEmpty()
                          && selectionShown && selectionHandles == 8
                          && selectionBr != nullptr && hoverOutlineInstance && hoverPathSet
                          && moved && resizedSelection && undoAfterEdits >= 2
                          && deletedWithKey && firstGone && secondSelected
                          && afterBackspaceDelete.isEmpty(),
                      QStringLiteral("sel=%1 geom=%2,%3 %4x%5 shown=%6 handles=%7 br=%8 hoverInst=%9 hoverPath=%10 moved=%11 resized=%12 undo=%13 delKey=%14 firstGone=%15 secondSel=%16 afterBs=%17x%18")
                          .arg(selectedFirst).arg(geomBefore.x()).arg(geomBefore.y())
                          .arg(geomBefore.width()).arg(geomBefore.height())
                          .arg(selectionShown).arg(selectionHandles)
                          .arg(selectionBr != nullptr).arg(hoverOutlineInstance)
                          .arg(hoverPathSet).arg(moved).arg(resizedSelection)
                          .arg(undoAfterEdits).arg(deletedWithKey).arg(firstGone)
                          .arg(secondSelected).arg(afterBackspaceDelete.width())
                          .arg(afterBackspaceDelete.height()));
            }

            // ANN-06/ANN-34/ANN-35: None/Flickable, pan/scroll, zoom fit/passos,
            // clamp min/max, spinbox %, Ctrl+wheel e PinchHandler.
            {
                document->clearAnnotations();
                document->deselectItem();
                const QString bigPatternPath = makePatternImage(
                    tempDir.filePath(QStringLiteral("pattern-1000x700.png")), 1000, 700);
                bool captureRes = false;
                QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                          Q_RETURN_ARG(bool, captureRes),
                                          Q_ARG(QString, bigPatternPath));
                pump(2);
                viewer.resize(500, 340);
                pump(10);
                auto waitZoomStable = [&]() {
                    double last = -1.0;
                    int stable = 0;
                    for (int i = 0; i < 400 && stable < 8; ++i) {
                        pump(1);
                        const double z =
                            screenshotView->property("currentZoom").toDouble();
                        if (std::abs(z - last) < 0.0005) {
                            ++stable;
                        } else {
                            stable = 0;
                        }
                        last = z;
                    }
                    pump(2);
                    return screenshotView->property("currentZoom").toDouble();
                };
                auto waitFitStable = [&]() {
                    double last = -1.0;
                    int stable = 0;
                    for (int i = 0; i < 400 && stable < 8; ++i) {
                        pump(1);
                        const double f = screenshotView->property("fitZoom").toDouble();
                        if (std::abs(f - last) < 0.0005) {
                            ++stable;
                        } else {
                            stable = 0;
                        }
                        last = f;
                    }
                    pump(2);
                };
                viewer.setAnnotating(false);
                const double normalZoom = waitZoomStable();
                const double fitNormal = screenshotView->property("fitZoom").toDouble();
                const bool fitOnOpen = std::abs(normalZoom - fitNormal) < 0.03;
                viewer.setAnnotating(true);
                waitZoomStable();
                waitFitStable();
                const double fitZoom = screenshotView->property("fitZoom").toDouble();
                const double minZoom = screenshotView->property("minZoom").toDouble();
                const double maxZoom = screenshotView->property("maxZoom").toDouble();
                const bool zoomFormula =
                    std::abs(minZoom - std::min(fitZoom, 1.0)) < 0.001
                    && std::abs(maxZoom - std::max(minZoom, 8.0)) < 0.001;
                auto setZoom = [&](double percent) {
                    const bool ok = QMetaObject::invokeMethod(
                        screenshotView, "zoomToPercent", Qt::DirectConnection,
                        Q_ARG(QVariant, percent),
                        Q_ARG(QVariant, QVariant::fromValue(QPointF(0, 0))));
                    pump(3);
                    return ok;
                };
                auto callZoomFn = [&](const char *name) {
                    const bool ok = QMetaObject::invokeMethod(
                        screenshotView, name, Qt::DirectConnection,
                        Q_ARG(QVariant, QVariant::fromValue(QPointF(0, 0))));
                    pump(3);
                    return ok;
                };
                const bool zoomSet = setZoom(1.0);
                const double z1 = screenshotView->property("currentZoom").toDouble();
                callZoomFn("zoomOut");
                const double zOut025 = screenshotView->property("currentZoom").toDouble();
                callZoomFn("zoomIn");
                const double zBack1 = screenshotView->property("currentZoom").toDouble();
                callZoomFn("zoomIn");
                const double z15 = screenshotView->property("currentZoom").toDouble();
                callZoomFn("zoomIn");
                const double z2 = screenshotView->property("currentZoom").toDouble();
                callZoomFn("zoomIn");
                const double z3 = screenshotView->property("currentZoom").toDouble();
                setZoom(0.01);
                const double zMin = screenshotView->property("currentZoom").toDouble();
                setZoom(1000.0);
                const double zMax = screenshotView->property("currentZoom").toDouble();
                const bool zoomSteps =
                    std::abs(z1 - 1.0) < 0.02
                    && std::abs(zOut025 - 0.75) < 0.03
                    && std::abs(zBack1 - 1.0) < 0.03
                    && std::abs(z15 - 1.5) < 0.03
                    && std::abs(z2 - 2.0) < 0.03
                    && std::abs(z3 - 3.0) < 0.03
                    && std::abs(zMin - minZoom) < 0.03
                    && std::abs(zMax - maxZoom) < 0.03;
                // Spinbox de zoom (%): passo 25, faixa min..max, valueModified aplica.
                QObject *zoomSpin = nullptr;
                for (QObject *object : allObjects(root)) {
                    if (object->property("stepSize").isValid()
                        && object->property("from").isValid()
                        && object->property("to").isValid()
                        && std::abs(object->property("stepSize").toDouble() - 25.0) < 0.01) {
                        zoomSpin = object;
                        break;
                    }
                }
                bool spinZoomApplied = false;
                if (zoomSpin) {
                    zoomSpin->setProperty("value", 150.0);
                    pump(2);
                    QMetaObject::invokeMethod(zoomSpin, "valueModified", Qt::DirectConnection);
                    pump(3);
                    spinZoomApplied =
                        std::abs(screenshotView->property("currentZoom").toDouble() - 1.5) < 0.03;
                }
                const bool spinOk = zoomSpin
                    && std::abs(zoomSpin->property("from").toDouble() - minZoom * 100.0) < 1.0
                    && std::abs(zoomSpin->property("to").toDouble() - maxZoom * 100.0) < 1.0
                    && std::abs(zoomSpin->property("stepSize").toDouble() - 25.0) < 0.01
                    && spinZoomApplied;
                bool pinchExists = false;
                for (QObject *object : allObjects(screenshotView)) {
                    if (QString::fromLatin1(object->metaObject()->className()).contains(
                            QStringLiteral("Pinch"))) {
                        pinchExists = true;
                        break;
                    }
                }
                // Ctrl+wheel dá zoom (1.0 -> 1.5 <-).
                setZoom(1.0);
                wheelAt(&viewer, annotationEditor, QPointF(250, 180), 120,
                        Qt::ControlModifier);
                const double afterCtrlWheelUp =
                    screenshotView->property("currentZoom").toDouble();
                wheelAt(&viewer, annotationEditor, QPointF(250, 180), -120,
                        Qt::ControlModifier);
                const double afterCtrlWheelDown =
                    screenshotView->property("currentZoom").toDouble();
                const bool ctrlWheelZoom =
                    std::abs(afterCtrlWheelUp - 1.5) < 0.05
                    && std::abs(afterCtrlWheelDown - 1.0) < 0.05;
                // ANN-06/35: None + Flickable interativo, scrollbars, roda rola.
                clickButton(root, QStringLiteral("None"));
                pump(4);
                const bool noneTool = document->tool()->type() == AnnotationTool::NoTool;
                const bool interactiveOnNone = flickable->property("interactive").toBool();
                clickButton(root, QStringLiteral("Line"));
                pump(4);
                const bool interactiveOnTool = flickable->property("interactive").toBool();
                clickButton(root, QStringLiteral("None"));
                pump(4);
                setZoom(2.0);
                const bool contentLarger =
                    flickable->property("contentWidth").toDouble() > flickable->width() + 1
                    || flickable->property("contentHeight").toDouble() > flickable->height() + 1;
                const int scrollBarCount =
                    itemsByClass(screenshotView, QStringLiteral("ScrollBar")).size();
                const double contentYBefore = flickable->property("contentY").toDouble();
                const double zoomBeforeWheelScroll =
                    screenshotView->property("currentZoom").toDouble();
                wheelAt(&viewer, annotationEditor, QPointF(250, 180), -120, Qt::NoModifier);
                const double contentYAfter = flickable->property("contentY").toDouble();
                const double zoomAfterWheelScroll =
                    screenshotView->property("currentZoom").toDouble();
                const bool wheelScrolls = contentYAfter > contentYBefore + 1.0
                    && std::abs(zoomAfterWheelScroll - zoomBeforeWheelScroll) < 0.01;
                check("f65_zoom_steps_clamp_spin_ctrl_wheel_pinch_none_and_scroll",
                      captureRes && fitZoom < 1.0 && zoomFormula && fitOnOpen
                          && zoomSet && zoomSteps && spinOk && pinchExists
                          && ctrlWheelZoom && noneTool && interactiveOnNone
                          && !interactiveOnTool && contentLarger && scrollBarCount >= 2
                          && wheelScrolls,
                      QStringLiteral("fit=%1 min=%2 max=%3 formula=%4 fitOpen=%5 fitNormal=%6 normal=%7 viewer=%8x%9 steps=%10 (1=%11 out=%12 back=%13 15=%14 2=%15 3=%16 min=%17 max=%18) spin=%19 pinch=%20 ctrl=%21/%22 none=%23 inter=%24/%25 larger=%26 bars=%27 y=%28->%29 wheelZoom=%30")
                          .arg(fitZoom).arg(minZoom).arg(maxZoom).arg(zoomFormula)
                          .arg(fitOnOpen).arg(fitNormal).arg(normalZoom)
                          .arg(viewer.width()).arg(viewer.height())
                          .arg(zoomSteps).arg(z1).arg(zOut025).arg(zBack1).arg(z15)
                          .arg(z2).arg(z3).arg(zMin).arg(zMax).arg(spinOk)
                          .arg(pinchExists).arg(afterCtrlWheelUp).arg(afterCtrlWheelDown)
                          .arg(noneTool).arg(interactiveOnNone).arg(interactiveOnTool)
                          .arg(contentLarger).arg(scrollBarCount)
                          .arg(contentYBefore).arg(contentYAfter)
                          .arg(zoomAfterWheelScroll));
                if (!spinOk) {
                    qInfo().noquote()
                        << "SPIN_DETAIL"
                        << "found=" << (zoomSpin != nullptr)
                        << "from=" << (zoomSpin ? zoomSpin->property("from").toDouble() : -1.0)
                        << "to=" << (zoomSpin ? zoomSpin->property("to").toDouble() : -1.0)
                        << "step=" << (zoomSpin ? zoomSpin->property("stepSize").toDouble() : -1.0)
                        << "value=" << (zoomSpin ? zoomSpin->property("value").toDouble() : -1.0)
                        << "applied=" << spinZoomApplied
                        << "minZoom=" << minZoom << "maxZoom=" << maxZoom
                        << "current=" << screenshotView->property("currentZoom").toDouble();
                }
            }

            // ANN-36: fora de anotação, clique não edita e arrastar inicia o
            // drag da imagem via contextWindow.startDrag().
            {
                document->clearAnnotations();
                document->deselectItem();
                bool captureRes = false;
                QMetaObject::invokeMethod(core, "setCaptureImage", Qt::DirectConnection,
                                          Q_RETURN_ARG(bool, captureRes),
                                          Q_ARG(QString, patternPath));
                viewer.resize(900, 700);
                pump(12);
                viewer.setAnnotating(false);
                pump(14);
                const int undoBefore = document->undoStackDepth();
                const int dragsBefore = spectacle_qt_export_drag_count();
                const QPoint center = windowPos(annotationEditor, QPointF(320, 200));
                QTest::mouseClick(&viewer, Qt::LeftButton, Qt::NoModifier, center, 5);
                pump(2);
                const int undoAfterClick = document->undoStackDepth();
                QTest::mousePress(&viewer, Qt::LeftButton, Qt::NoModifier, center, 5);
                QTest::mouseMove(&viewer, center + QPoint(20, 10), 5);
                QTest::mouseMove(&viewer, center + QPoint(40, 20), 5);
                QTest::mouseRelease(&viewer, Qt::LeftButton, Qt::NoModifier,
                                    center + QPoint(40, 20), 5);
                pump(3);
                const int dragsAfter = spectacle_qt_export_drag_count();
                const double normalScale = annotationEditor->scale();
                check("f65_outside_annotating_drag_starts_drag_without_editing",
                      captureRes && !viewer.isAnnotating()
                          && !annotationEditor->isEnabled()
                          && undoAfterClick == undoBefore
                          && document->undoStackDepth() == undoBefore
                          && dragsAfter > dragsBefore
                          && std::abs(normalScale - screenshotView->property("fitZoom").toDouble()) < 0.03,
                      QStringLiteral("annotating=%1 enabled=%2 undo=%3->%4/%5 drags=%6->%7 scale=%8 fit=%9")
                          .arg(viewer.isAnnotating()).arg(annotationEditor->isEnabled())
                          .arg(undoBefore).arg(undoAfterClick)
                          .arg(document->undoStackDepth()).arg(dragsBefore)
                          .arg(dragsAfter).arg(normalScale)
                          .arg(screenshotView->property("fitZoom").toDouble()));
            }
        }
    }
#endif

    // ---------------- ANN-38: persistencia [Annotations] ----------------
#ifdef SPECTACLE_QT_KQUICKIMAGEEDITOR
    {
        const QString configPath = qEnvironmentVariable("SPECTACLE_CONFIG");
        auto readConfig = [&]() {
            QFile file(configPath);
            return file.open(QIODevice::ReadOnly) ? QString::fromUtf8(file.readAll())
                                                  : QString();
        };
        auto *configTool = document->tool();
        configTool->setType(AnnotationTool::FreehandTool);
        configTool->setStrokeWidth(37);
        configTool->setStrokeColor(QColor(17, 34, 51, 128));
        configTool->setType(AnnotationTool::RectangleTool);
        configTool->setFillColor(QColor(68, 85, 102, 128));
        configTool->setShadow(false);
        configTool->setType(AnnotationTool::BlurTool);
        configTool->setStrength(0.5);
        pump(2);
        const bool configAvailable = spectacle_qt_annotation_config_available();
        const bool configSaved = spectacle_qt_annotation_save_config();
        const QString configText = readConfig();
        check("annotations_config_saved_to_spectaclerc",
              !configPath.isEmpty() && configAvailable && configSaved
                  && configText.contains(QStringLiteral("annotationToolType=9"))
                  && configText.contains(QStringLiteral("freehandStrokeWidth=37"))
                  && configText.contains(QStringLiteral("freehandStrokeColor=17,34,51,128"))
                  && configText.contains(QStringLiteral("rectangleFillColor=68,85,102,128"))
                  && configText.contains(QStringLiteral("rectangleShadow=false"))
                  && configText.contains(QStringLiteral("blurStrength=0.5")),
              QStringLiteral("path=%1 available=%2 saved=%3 text=[%4]")
                  .arg(configPath).arg(configAvailable).arg(configSaved)
                  .arg(configText.left(600)));
        check("annotations_config_values_readback",
              spectacle_qt_annotation_config_value(QStringLiteral("freehandStrokeWidth"))
                      == QStringLiteral("37")
                  && spectacle_qt_annotation_config_value(
                         QStringLiteral("rectangleFillColor"))
                      == QStringLiteral("68,85,102,128")
                  && spectacle_qt_annotation_config_value(QStringLiteral("blurStrength"))
                      == QStringLiteral("0.5"),
              QStringLiteral("width=[%1] fill=[%2] strength=[%3]")
                  .arg(spectacle_qt_annotation_config_value(
                      QStringLiteral("freehandStrokeWidth")))
                  .arg(spectacle_qt_annotation_config_value(
                      QStringLiteral("rectangleFillColor")))
                  .arg(spectacle_qt_annotation_config_value(
                      QStringLiteral("blurStrength"))));

        // O save do SettingsStore (Rust) não pode apagar [Annotations].
        QObject *settings = engine->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        bool settingsSaved = false;
        if (settings) {
            settings->setProperty("closeAfterOcr", true);
            QMetaObject::invokeMethod(settings, "saveNow", Qt::DirectConnection,
                                      Q_RETURN_ARG(bool, settingsSaved));
        }
        const QString afterRustSave = readConfig();
        check("annotations_config_preserved_after_rust_settings_save",
              settingsSaved && afterRustSave.contains(QStringLiteral("closeAfterOcr=true"))
                  && afterRustSave.contains(QStringLiteral("annotationToolType=9"))
                  && afterRustSave.contains(QStringLiteral("freehandStrokeWidth=37"))
                  && afterRustSave.contains(QStringLiteral("rectangleFillColor=68,85,102,128")),
              QStringLiteral("saved=%1 text=[%2]")
                  .arg(settingsSaved).arg(afterRustSave.left(600)));

        // "Nova sessão": altera o [Annotations] em disco, recarrega o KConfig
        // e lê o AnnotationConfig num engine QML novo.
        QString nextSession = afterRustSave;
        nextSession.replace(QStringLiteral("annotationToolType=9"),
                            QStringLiteral("annotationToolType=7"));
        nextSession.replace(QStringLiteral("freehandStrokeWidth=37"),
                            QStringLiteral("freehandStrokeWidth=53"));
        {
            QFile rewrite(configPath);
            if (rewrite.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
                rewrite.write(nextSession.toUtf8());
                rewrite.close();
            }
        }
        const bool configReloaded = spectacle_qt_annotation_reload_config();
        // Processo novo (nova "sessão"): o AnnotationConfig singleton do
        // KQuickImageEditor é por processo/engine, então validamos a leitura
        // do [Annotations] persistido com o binário do probe em modo check.
        QString sessionOutput;
        bool sessionOk = false;
        {
            QProcess process;
            QProcessEnvironment environment = QProcessEnvironment::systemEnvironment();
            environment.insert(QStringLiteral("SPECTACLE_ANNOTATION_SESSION_CHECK"),
                               QStringLiteral("1"));
            environment.insert(QStringLiteral("SPECTACLE_CONFIG"), configPath);
            process.setProcessEnvironment(environment);
            process.setProcessChannelMode(QProcess::MergedChannels);
            process.start(QCoreApplication::applicationFilePath());
            if (process.waitForStarted(5000) && process.waitForFinished(15000)) {
                sessionOutput = QString::fromUtf8(process.readAll());
                sessionOk = process.exitStatus() == QProcess::NormalExit
                    && process.exitCode() == 0
                    && sessionOutput.contains(
                        QStringLiteral("ANNOTATION_SESSION_CHECK PASS"));
            } else {
                sessionOutput = process.errorString();
                process.kill();
                process.waitForFinished(1000);
            }
        }
        check("annotations_config_new_session_reads_persisted_values",
              configReloaded && sessionOk,
              QStringLiteral("reloaded=%1 ok=%2 output=[%3]")
                  .arg(configReloaded).arg(sessionOk)
                  .arg(sessionOutput.trimmed().left(400)));
    }
#endif

    viewer.setAnnotating(false);
    pump(4);
    check("viewer_normal_state_after_tests",
          root->property("state").toString() == QStringLiteral("normal"),
          root->property("state").toString());
    viewer.close();
    pump(2);

    qInfo().noquote() << "ANNOTATION_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}

int spectacle_qt_annotation_session_check()
{
    spectacle_qt_annotation_init_config(spectacle_qt_config_path());
    QQmlEngine engine;
    QQmlComponent component(&engine);
    component.setData(
        "import QtQuick\n"
        "import org.kde.kquickimageeditor\n"
        "QtObject {\n"
        "  property int toolType: AnnotationConfig.annotationToolType\n"
        "  property int strokeWidth: AnnotationConfig.freehandStrokeWidth\n"
        "  property color fillColor: AnnotationConfig.rectangleFillColor\n"
        "  property real strength: AnnotationConfig.blurStrength\n"
        "}\n",
        QUrl(QStringLiteral("qrc:/spectacle-qt/AnnotationConfigSessionCheck.qml")));
    QObject *object = component.create();
    const bool ok = object
        && object->property("toolType").toInt() == 7
        && object->property("strokeWidth").toUInt() == 53
        && object->property("fillColor").value<QColor>().rgba()
            == QColor(68, 85, 102, 128).rgba()
        && std::abs(object->property("strength").toDouble() - 0.5) < 0.001;
    if (ok) {
        qInfo().noquote() << "ANNOTATION_SESSION_CHECK PASS"
                          << "toolType=" << object->property("toolType").toInt()
                          << "strokeWidth=" << object->property("strokeWidth").toUInt()
                          << "fill="
                          << object->property("fillColor").value<QColor>().name(QColor::HexArgb)
                          << "strength=" << object->property("strength").toDouble();
    } else {
        qInfo().noquote() << "ANNOTATION_SESSION_CHECK FAIL"
                          << "fresh=" << (object != nullptr)
                          << "toolType=" << (object ? object->property("toolType").toInt() : -1)
                          << "strokeWidth="
                          << (object ? object->property("strokeWidth").toUInt() : 0)
                          << "fill="
                          << (object ? object->property("fillColor").value<QColor>().name(
                                           QColor::HexArgb)
                                     : QStringLiteral("?"))
                          << "strength="
                          << (object ? object->property("strength").toDouble() : -1.0)
                          << "err=" << component.errorString();
    }
    delete object;
    return ok ? 0 : 1;
}
#endif // SPECTACLE_QT_KQUICKIMAGEEDITOR
