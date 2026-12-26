#include "overlay_selftest.h"

#include <QCoreApplication>
#include <QDebug>
#include <QGuiApplication>
#include <QMetaObject>
#include <QObject>
#include <QQuickItem>
#include <QQuickWindow>
#include <QQmlEngine>
#include <QSize>
#include <QSizeF>
#include <QString>
#include <QStringList>
#include <cmath>

#include "capture_window.h"
#include "spectacle-qt/src/selection.cxxqt.h"

namespace {
bool near(qreal a, qreal b)
{
    return std::abs(a - b) < 1e-6;
}

int countClass(QObject *root, const QString &needle)
{
    int count = 0;
    const auto children = root->findChildren<QObject *>();
    for (QObject *child : children) {
        if (QString::fromLatin1(child->metaObject()->className()).contains(needle)) {
            ++count;
        }
    }
    return count;
}

QObject *findFirstClass(QObject *root, const QString &needle)
{
    const auto children = root->findChildren<QObject *>();
    for (QObject *child : children) {
        if (QString::fromLatin1(child->metaObject()->className()).contains(needle)) {
            return child;
        }
    }
    return nullptr;
}

void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
}
}

int spectacle_qt_overlay_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "OVERLAY_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "OVERLAY_TEST FAIL" << name << "detail=" << detail;
        }
    };

    CaptureWindow window;
    const bool loaded = window.loadOverlay();
    check("load_overlay", loaded);
    if (!loaded) {
        qInfo().noquote() << "OVERLAY_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    window.show();
    pump();

    QQuickItem *root = window.overlayRoot();
    auto *editor = qobject_cast<spectacle_qt::SelectionEditor *>(
        window.engine()->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SelectionEditor")));
    check("selection_editor_singleton", editor != nullptr);
    if (!editor) {
        qInfo().noquote() << "OVERLAY_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    auto *selection = editor->getSelection();

    const QRectF viewportRect = root->property("viewportRect").toRectF();
    const QSize initialRawSize = root->property("rawSelectionSize").toSize();
    const QRectF screensRect = editor->getScreensRect();
    check("screens_rect_configured",
          screensRect.width() > 0 && screensRect.height() > 0,
          QStringLiteral("%1x%2").arg(screensRect.width()).arg(screensRect.height()));
    check("viewport_rect_matches_screen",
          near(viewportRect.x(), screensRect.x()) && near(viewportRect.y(), screensRect.y())
              && near(viewportRect.width(), screensRect.width())
              && near(viewportRect.height(), screensRect.height()),
          QStringLiteral("viewport=%1,%2 %3x%4 screens=%5,%6 %7x%8")
              .arg(viewportRect.x()).arg(viewportRect.y()).arg(viewportRect.width()).arg(viewportRect.height())
              .arg(screensRect.x()).arg(screensRect.y()).arg(screensRect.width()).arg(screensRect.height()));
    check("initial_selection_empty", selection->getEmpty());
    check("initial_raw_selection_size",
          initialRawSize.width() == int(std::round(screensRect.width()))
              && initialRawSize.height() == int(std::round(screensRect.height())),
          QStringLiteral("%1x%2").arg(initialRawSize.width()).arg(initialRawSize.height()));

    // AnnotationDocument criado no prelude e ligado ao AnnotationEditor real.
    const QVariant document = root->property("document");
    QObject *documentObject = document.value<QObject *>();
    check("annotation_document_bound", documentObject != nullptr,
          documentObject ? QString::fromLatin1(documentObject->metaObject()->className())
                         : QStringLiteral("null"));
    check("annotation_editor_loaded", countClass(root, QStringLiteral("AnnotationEditor")) >= 1,
          QString::number(countClass(root, QStringLiteral("AnnotationEditor"))));
    check("annotation_editor_viewport_type",
          findFirstClass(root, QStringLiteral("AnnotationEditor")) != nullptr);

    // ANN-07: no overlay fullscreen o botão Crop vira None (não CropTool).
    {
        QObject *cropButton = nullptr;
        for (QObject *child : root->findChildren<QObject *>()) {
            if (child->property("text").toString() == QStringLiteral("Crop")
                && child->metaObject()->indexOfMethod("clicked()") >= 0) {
                cropButton = child;
                break;
            }
        }
        QObject *tool = documentObject ? documentObject->property("tool").value<QObject *>()
                                       : nullptr;
        if (tool) {
            tool->setProperty("type", 3); // FreehandTool
        }
        const bool clicked = cropButton
            && QMetaObject::invokeMethod(cropButton, "clicked", Qt::DirectConnection);
        pump(4);
        check("overlay_crop_button_maps_to_none_tool",
              cropButton && tool && clicked && tool->property("type").toInt() == 0,
              QStringLiteral("button=%1 tool=%2 clicked=%3 type=%4")
                  .arg(cropButton != nullptr).arg(tool != nullptr).arg(clicked)
                  .arg(tool ? tool->property("type").toInt() : -1));
    }

    // Componentes QML reais do overlay instanciados.
    const int handleCount = countClass(root, QStringLiteral("Handle"));
    const int dashedCount = countClass(root, QStringLiteral("DashedOutline"));
    const int toolbarCount = countClass(root, QStringLiteral("FloatingToolBar"));
    const int toolButtonCount = countClass(root, QStringLiteral("ToolButton"));
    const int buttonGridCount = countClass(root, QStringLiteral("ButtonGrid"));
    const int annotationsBarCount = countClass(root, QStringLiteral("AnnotationsToolBarContents"));
    const int undoRedoCount = countClass(root, QStringLiteral("UndoRedoGroup"));
    check("selection_handles_instantiated", handleCount >= 8, QString::number(handleCount));
    check("dashed_outline_instantiated", dashedCount >= 1, QString::number(dashedCount));
    check("floating_toolbars_instantiated", toolbarCount >= 2, QString::number(toolbarCount));
    check("tool_buttons_instantiated", toolButtonCount >= 4, QString::number(toolButtonCount));
    check("button_grids_instantiated", buttonGridCount >= 1, QString::number(buttonGridCount));
    check("annotations_toolbar_contents_loaded", annotationsBarCount >= 1,
          QString::number(annotationsBarCount));
    check("undo_redo_loaded", undoRedoCount >= 1, QString::number(undoRedoCount));

    // Arrastar fora cria a seleção (100,100) -> (300,250) = 201x151 em DPR 1.
    window.sendMousePress(QPointF(100, 100), Qt::LeftButton);
    check("press_outside_drag_location", editor->getDragLocation() == 1,
          QString::number(editor->getDragLocation()));
    window.sendMouseMove(QPointF(300, 250), Qt::LeftButton);
    pump(2);
    check("drag_selection_rect",
          near(selection->getX(), 100) && near(selection->getY(), 100)
              && near(selection->getWidth(), 201) && near(selection->getHeight(), 151),
          QStringLiteral("%1,%2 %3x%4").arg(selection->getX()).arg(selection->getY())
              .arg(selection->getWidth()).arg(selection->getHeight()));
    check("selection_not_empty", !selection->getEmpty());
    check("handles_rect_updated",
          near(editor->getHandlesRect().x(), 91) && near(editor->getHandlesRect().y(), 91)
              && near(editor->getHandlesRect().width(), 219) && near(editor->getHandlesRect().height(), 169),
          QStringLiteral("%1,%2 %3x%4").arg(editor->getHandlesRect().x()).arg(editor->getHandlesRect().y())
              .arg(editor->getHandlesRect().width()).arg(editor->getHandlesRect().height()));
    pump(4);
    check("finalizer_toolbar_loaded",
          countClass(root, QStringLiteral("FloatingToolBar")) >= 3,
          QString::number(countClass(root, QStringLiteral("FloatingToolBar"))));
    check("finalizer_button_grid_loaded",
          countClass(root, QStringLiteral("ButtonGrid")) >= 2,
          QString::number(countClass(root, QStringLiteral("ButtonGrid"))));
    const QSize rawAfter = root->property("rawSelectionSize").toSize();
    check("qml_raw_selection_size_updated", rawAfter.width() == 201 && rawAfter.height() == 151,
          QStringLiteral("%1x%2").arg(rawAfter.width()).arg(rawAfter.height()));
    QObject *dashed = findFirstClass(root, QStringLiteral("DashedOutline"));
    check("dashed_outline_visible_when_selected", dashed && dashed->property("visible").toBool(),
          dashed ? dashed->property("visible").toString() : QStringLiteral("missing"));

    window.sendMouseRelease(QPointF(300, 250), Qt::LeftButton);
    check("release_without_accept", window.acceptedCount() == 0,
          QString::number(window.acceptedCount()));
    check("drag_location_reset", editor->getDragLocation() == 0,
          QString::number(editor->getDragLocation()));

    // Hover dentro da seleção: cursor OpenHand no engine e no QQuickItem raiz.
    window.sendHoverMove(QPointF(150, 150));
    pump(2);
    check("hover_cursor_open_hand", editor->cursorShape() == 17,
          QStringLiteral("%1 pos=%2,%3 mouse=%4,%5 geom=%6,%7 %8x%9")
              .arg(editor->cursorShape())
              .arg(window.position().x()).arg(window.position().y())
              .arg(editor->property("mousePosition").toPointF().x())
              .arg(editor->property("mousePosition").toPointF().y())
              .arg(window.geometry().x()).arg(window.geometry().y())
              .arg(window.geometry().width()).arg(window.geometry().height()));
    check("qml_item_cursor_updated", root->cursor().shape() == Qt::OpenHandCursor,
          QString::number(int(root->cursor().shape())));

    // Setas: Left (15 px), Shift+Left (1 px físico em DPR 1 + lupa).
    window.sendKeyPress(Qt::Key_Left);
    window.sendKeyRelease(Qt::Key_Left);
    check("arrow_left_moves", near(selection->getX(), 85), QString::number(selection->getX()));
    window.sendKeyPress(Qt::Key_Left, Qt::ShiftModifier);
    check("arrow_shift_left_moves_and_magnifier",
          near(selection->getX(), 84) && editor->getShowMagnifier(),
          QStringLiteral("x=%1 shown=%2").arg(selection->getX()).arg(editor->getShowMagnifier()));
    window.sendKeyRelease(Qt::Key_Left, Qt::ShiftModifier);
    window.sendKeyRelease(Qt::Key_Shift, Qt::ShiftModifier);
    check("magnifier_hidden_after_shift_release", !editor->getShowMagnifier());

    // Return aceita e o sinal accepted chega ao CaptureWindow.
    window.sendKeyPress(Qt::Key_Return);
    window.sendKeyRelease(Qt::Key_Return);
    pump(2);
    const QRectF accepted1 = window.lastAcceptedRect();
    check("return_accepts_selection",
          window.acceptedCount() == 1 && near(accepted1.x(), 84) && near(accepted1.y(), 100)
              && near(accepted1.width(), 201) && near(accepted1.height(), 151),
          QStringLiteral("count=%1 rect=%2,%3 %4x%5").arg(window.acceptedCount())
              .arg(accepted1.x()).arg(accepted1.y()).arg(accepted1.width()).arg(accepted1.height()));

    // Botão direito limpa; duplo clique com seleção vazia aceita screensRect.
    window.sendMousePress(QPointF(150, 150), Qt::RightButton);
    check("right_click_clears_selection", selection->getEmpty());
    window.sendMouseRelease(QPointF(150, 150), Qt::RightButton);
    window.sendHoverMove(QPointF(120, 120));
    window.sendMouseDoubleClick(QPointF(120, 120), Qt::LeftButton);
    pump(2);
    const QRectF accepted2 = window.lastAcceptedRect();
    check("double_click_empty_accepts_screens",
          window.acceptedCount() == 2 && near(accepted2.width(), screensRect.width())
              && near(accepted2.height(), screensRect.height()),
          QStringLiteral("count=%1 rect=%2x%3").arg(window.acceptedCount())
              .arg(accepted2.width()).arg(accepted2.height()));

    // Botão Accept do CaptureWindow chama SelectionEditor.acceptSelection().
    editor->setSelectionRect(50, 60, 70, 80);
    const bool accepted = window.accept();
    pump(2);
    const QRectF accepted3 = window.lastAcceptedRect();
    check("capture_window_accept_invokable",
          accepted && window.acceptedCount() == 3 && near(accepted3.x(), 50)
              && near(accepted3.y(), 60) && near(accepted3.width(), 70)
              && near(accepted3.height(), 80),
          QStringLiteral("ok=%1 count=%2 rect=%3,%4 %5x%6").arg(accepted)
              .arg(window.acceptedCount()).arg(accepted3.x()).arg(accepted3.y())
              .arg(accepted3.width()).arg(accepted3.height()));

    // ---------------- Multi-tela / sincronização de CaptureWindows ----------------
    {
        QObject *settings = window.engine()->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        if (settings) {
            settings->setProperty("rememberSelectionRect", 0); // Never: reset limpa
        }
        check("multi_settings_remember_never",
              settings && settings->property("rememberSelectionRect").toInt() == 0,
              settings ? settings->property("rememberSelectionRect").toString() : QStringLiteral("missing"));
        editor->setSelectionRect(10, 10, 50, 60);
        check("multi_setup_selection_non_empty", !selection->getEmpty());

        CaptureWindow second;
        int secondExposedCount = 0;
        QObject::connect(&second, &CaptureWindow::allExposed, &second, [&secondExposedCount]() {
            ++secondExposedCount;
        });
        const bool secondLoaded = second.loadOverlay();
        second.show();
        pump(6);
        check("multi_load_and_show", secondLoaded && second.isExposed());
        check("multi_instances_list",
              CaptureWindow::instances().size() == 2 && window.captureWindows().size() == 2
                  && second.captureWindows().size() == 2,
              QStringLiteral("instances=%1 qml=%2")
                  .arg(CaptureWindow::instances().size())
                  .arg(window.captureWindows().size()));
        check("multi_all_exposed_signal", secondExposedCount >= 1,
              QString::number(secondExposedCount));
        check("multi_all_exposed_resets_selection", selection->getEmpty(),
              QStringLiteral("rect=%1,%2 %3x%4").arg(selection->getX()).arg(selection->getY())
                  .arg(selection->getWidth()).arg(selection->getHeight()));
        const qreal expectedDpr = std::max(window.devicePixelRatio(), second.devicePixelRatio());
        check("multi_max_device_pixel_ratio",
              near(window.maxDevicePixelRatio(), expectedDpr)
                  && near(second.maxDevicePixelRatio(), expectedDpr),
              QStringLiteral("main=%1 second=%2 expected=%3")
                  .arg(window.maxDevicePixelRatio()).arg(second.maxDevicePixelRatio()).arg(expectedDpr));
        check("multi_screens_rect_union",
              near(editor->getScreensRect().width(), screensRect.width())
                  && near(editor->getScreensRect().height(), screensRect.height()),
              QStringLiteral("%1x%2").arg(editor->getScreensRect().width()).arg(editor->getScreensRect().height()));

        check("multi_initial_title_synced",
              window.title() == QStringLiteral("Unsaved*") && second.title() == QStringLiteral("Unsaved*"),
              window.title() + QStringLiteral("|") + second.title());
        CaptureWindow::setTitleForAll(CaptureWindow::Previous);
        check("multi_previous_title_restored",
              window.title() == QStringLiteral("Spectacle") && second.title() == QStringLiteral("Spectacle"),
              window.title() + QStringLiteral("|") + second.title());

        // Sincronização de visibilidade: esconder uma esconde as demais.
        second.hide();
        pump(4);
        check("multi_visibility_sync_hide", !window.isVisible() && !second.isVisible(),
              QStringLiteral("main=%1 second=%2").arg(window.isVisible()).arg(second.isVisible()));
        CaptureWindow::setVisibilityForAll(QWindow::FullScreen);
        pump(6);
        check("multi_visibility_for_all_fullscreen", window.isVisible() && second.isVisible(),
              QStringLiteral("main=%1 second=%2").arg(window.isVisible()).arg(second.isVisible()));
    }
    check("multi_instance_unregistered_on_destroy", CaptureWindow::instances().size() == 1,
          QString::number(CaptureWindow::instances().size()));

    // Tela removida: a janela correspondente sai da lista sem crash.
    {
        CaptureWindow removed;
        const bool removedLoaded = removed.loadOverlay();
        removed.show();
        pump(4);
        const int before = CaptureWindow::instances().size();
        removed.handleScreenRemoved(removed.screenToFollow());
        pump(2);
        check("screen_removed_unregisters_capture_window",
              removedLoaded && before == 2 && CaptureWindow::instances().size() == 1
                  && !removed.isVisible(),
              QStringLiteral("before=%1 after=%2 visible=%3")
                  .arg(before).arg(CaptureWindow::instances().size()).arg(removed.isVisible()));
    }
    if (QObject *settings = window.engine()->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"))) {
        settings->setProperty("rememberSelectionRect", 2);
    }

    qInfo().noquote() << "OVERLAY_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
