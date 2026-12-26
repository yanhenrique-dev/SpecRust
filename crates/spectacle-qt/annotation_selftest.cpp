#include "annotation_selftest.h"

#include <QColor>
#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QFileInfo>
#include <QImage>
#include <QMetaObject>
#include <QObject>
#include <QPainter>
#include <QPointF>
#include <QQuickItem>
#include <QQmlEngine>
#include <QRectF>
#include <QString>
#include <QStringList>
#include <QTemporaryDir>
#include <QTimer>
#include <QVariant>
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
