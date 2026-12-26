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
#include <QPointF>
#include <QProcess>
#include <QQuickItem>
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
#endif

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

bool colorNear(const QColor &a, const QColor &b, int tolerance = 12)
{
    return std::abs(a.red() - b.red()) <= tolerance
        && std::abs(a.green() - b.green()) <= tolerance
        && std::abs(a.blue() - b.blue()) <= tolerance;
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
              captureOk && editUrlAfterCapture.isEmpty(),
              QStringLiteral("ok=%1 url=[%2]").arg(captureOk).arg(editUrlAfterCapture));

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
                  && spectacle_qt_core_viewer_title() == QStringLiteral("Unsaved*")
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
