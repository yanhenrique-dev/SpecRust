#include "overlay_selftest.h"

#include <QCoreApplication>
#include <QColor>
#include <QKeyEvent>
#include <QWindow>
#include <QElapsedTimer>
#include <QQmlContext>
#include <QQmlExpression>
#include <QTest>
#include <QtTest/qtestkeyboard.h>
#include <QtTest/qtestmouse.h>
#include <QThread>
#include <QDebug>
#include <QGuiApplication>
#include <QMetaObject>
#include <QObject>
#include <QPalette>
#include <QQuickItem>
#include <QQuickWindow>
#include <QShortcut>
#include <QQmlEngine>
#include <QSize>
#include <QSizeF>
#include <QString>
#include <QStringList>
#include <cmath>
#include <functional>

#include "capture_window.h"
#include "spectacle-qt/src/selection.cxxqt.h"

#ifdef SPECTACLE_QT_LAYERSHELLQT
#include <LayerShellQt/Window>
#endif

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

QObject *findByName(QObject *root, const QString &name)
{
    if (!root) {
        return nullptr;
    }
    if (root->objectName() == name) {
        return root;
    }
    QObject *fallback = nullptr;
    for (QObject *object : root->findChildren<QObject *>()) {
        if (object->objectName() != name) {
            continue;
        }
        if (auto *item = qobject_cast<QQuickItem *>(object)) {
            if (item->window() != nullptr) {
                return object;
            }
        }
        if (!fallback) {
            fallback = object;
        }
    }
    return fallback;
}

int countVisibleClass(QObject *root, const QString &needle)
{
    int count = 0;
    if (!root) {
        return 0;
    }
    for (QObject *child : root->findChildren<QObject *>()) {
        if (QString::fromLatin1(child->metaObject()->className()).contains(needle)
            && child->property("visible").isValid()
            && child->property("visible").toBool()) {
            ++count;
        }
    }
    return count;
}

bool waitFor(const std::function<bool()> &predicate, int timeoutMs = 3000)
{
    QElapsedTimer timer;
    timer.start();
    while (timer.elapsed() < timeoutMs) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
        if (predicate()) {
            return true;
        }
        QThread::msleep(10);
    }
    QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    return predicate();
}

QStringList textsIn(QObject *root)
{
    QStringList texts;
    if (!root) {
        return texts;
    }
    for (QObject *object : root->findChildren<QObject *>()) {
        const QVariant text = object->property("text");
        if (text.isValid() && !text.toString().isEmpty()) {
            texts.append(text.toString());
        }
    }
    return texts;
}

QObject *findButton(QObject *root, const QString &text)
{
    if (!root) {
        return nullptr;
    }
    for (QObject *object : root->findChildren<QObject *>()) {
        if (object->property("text").toString() == text
            && object->metaObject()->indexOfSignal("clicked()") >= 0) {
            return object;
        }
    }
    return nullptr;
}

bool triggerActionButton(QObject *button)
{
    if (!button) {
        return false;
    }
    const QVariant actionVariant = button->property("action");
    if (actionVariant.isValid()) {
        if (QObject *action = actionVariant.value<QObject *>()) {
            if (action->metaObject()->indexOfMethod("trigger()") >= 0
                && QMetaObject::invokeMethod(action, "trigger", Qt::DirectConnection)) {
                return true;
            }
        }
    }
    return QMetaObject::invokeMethod(button, "clicked", Qt::DirectConnection);
}

QColor colorProperty(QObject *object, const char *name)
{
    return object ? object->property(name).value<QColor>() : QColor();
}

QRectF rectProperty(QObject *object)
{
    return object
        ? QRectF(object->property("x").toDouble(), object->property("y").toDouble(),
                 object->property("width").toDouble(), object->property("height").toDouble())
        : QRectF();
}

QRectF sceneRect(QObject *object)
{
    auto *item = qobject_cast<QQuickItem *>(object);
    if (!item) {
        return QRectF();
    }
    const QPointF topLeft = item->mapToScene(QPointF(0, 0));
    return QRectF(topLeft, QSizeF(item->width(), item->height()));
}

bool hasVisibleButtonText(QObject *root, const QString &text)
{
    if (!root) {
        return false;
    }
    for (QObject *object : root->findChildren<QObject *>()) {
        if (object->property("text").toString() == text
            && object->metaObject()->indexOfSignal("clicked()") >= 0
            && object->property("visible").toBool()) {
            return true;
        }
    }
    return false;
}

void sendKeyToWindow(QWindow *window, QEvent::Type type, int key,
                     Qt::KeyboardModifiers modifiers)
{
    QKeyEvent event(type, key, modifiers);
    QCoreApplication::sendEvent(window, &event);
}

void clickKeyOnWindow(QWindow *window, int key, Qt::KeyboardModifiers modifiers = Qt::NoModifier)
{
    sendKeyToWindow(window, QEvent::KeyPress, key, modifiers);
    sendKeyToWindow(window, QEvent::KeyRelease, key, modifiers);
}

bool approx(qreal a, qreal b, qreal tolerance = 1.5)
{
    return std::abs(a - b) <= tolerance;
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
    check("overlay_window_frameless_fullscreen_flags",
          window.flags().testFlag(Qt::FramelessWindowHint)
              && window.flags().testFlag(Qt::NoDropShadowWindowHint)
              && window.flags().testFlag(Qt::ExpandedClientAreaHint)
              && !window.flags().testFlag(Qt::WindowTransparentForInput)
              && CaptureWindow::lastXdgToplevelTag() == QStringLiteral("region-editor")
              && window.screenToFollow() != nullptr
              && window.geometry() == window.screenToFollow()->geometry()
              && window.isVisible(),
          QStringLiteral("flags=%1 geometry=%2 screenRect=%3 tag=%4 screen=%5")
              .arg(int(window.flags()))
              .arg(QStringLiteral("%1,%2 %3x%4").arg(window.geometry().x()).arg(window.geometry().y())
                   .arg(window.geometry().width()).arg(window.geometry().height()))
              .arg(window.screenToFollow()
                       ? QStringLiteral("%1,%2 %3x%4")
                             .arg(window.screenToFollow()->geometry().x())
                             .arg(window.screenToFollow()->geometry().y())
                             .arg(window.screenToFollow()->geometry().width())
                             .arg(window.screenToFollow()->geometry().height())
                       : QStringLiteral("none"))
              .arg(CaptureWindow::lastXdgToplevelTag())
              .arg(window.screenToFollow() != nullptr));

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

    // ---------------- F9.1: cobertura OVL completa ----------------
    {
        QObject *settings = window.engine()->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
        QObject *core = window.engine()->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
        QObject *screensRectItem = findByName(root, QStringLiteral("screensRectItem"));
        QObject *topOverlay = findByName(root, QStringLiteral("topOverlay"));
        QObject *bottomOverlay = findByName(root, QStringLiteral("bottomOverlay"));
        QObject *leftOverlay = findByName(root, QStringLiteral("leftOverlay"));
        QObject *rightOverlay = findByName(root, QStringLiteral("rightOverlay"));
        QObject *hintLoader = findByName(root, QStringLiteral("selectionHintLoader"));
        QObject *hint = findByName(root, QStringLiteral("selectionHint"));
        QObject *selectionRectangle = findByName(root, QStringLiteral("selectionRectangle"));
        QObject *mainToolBar = findByName(root, QStringLiteral("mainToolBar"));
        const bool hooksOk = settings && core && screensRectItem && topOverlay && bottomOverlay
            && leftOverlay && rightOverlay && hintLoader && selectionRectangle && mainToolBar;
        check("overlay_test_hooks_present", hooksOk,
              QStringLiteral("settings=%1 core=%2 screens=%3 overlays=%4/%5/%6/%7 hint=%8/%9 dashed=%10 main=%11")
                  .arg(settings != nullptr).arg(core != nullptr).arg(screensRectItem != nullptr)
                  .arg(topOverlay != nullptr).arg(bottomOverlay != nullptr)
                  .arg(leftOverlay != nullptr).arg(rightOverlay != nullptr)
                  .arg(hintLoader != nullptr).arg(hint != nullptr)
                  .arg(selectionRectangle != nullptr).arg(mainToolBar != nullptr));

        if (hooksOk) {
            settings->setProperty("useLightMaskColor", false);
            settings->setProperty("showMagnifier", 2);
            settings->setProperty("rememberSelectionRect", 0);
            editor->setSelectionRect(0, 0, 0, 0);
            pump(5);

            // OVL-03/19: máscara 0.25 preta sem seleção; dica de crop visível.
            const bool maskInitial = waitFor([&]() {
                return near(topOverlay->property("opacity").toDouble(), 0.25);
            });
            check("overlay_mask_quarter_black_empty",
                  maskInitial && colorProperty(topOverlay, "color") == QColor(Qt::black)
                      && !bottomOverlay->property("visible").toBool()
                      && !leftOverlay->property("visible").toBool()
                      && !rightOverlay->property("visible").toBool(),
                  QStringLiteral("opacity=%1 color=%2 visible=%3/%4/%5")
                      .arg(topOverlay->property("opacity").toDouble())
                      .arg(colorProperty(topOverlay, "color").name())
                      .arg(bottomOverlay->property("visible").toBool())
                      .arg(leftOverlay->property("visible").toBool())
                      .arg(rightOverlay->property("visible").toBool()));
            const bool hintShown = waitFor([&]() {
                return hintLoader->property("opacity").toDouble() > 0.9
                    && findByName(root, QStringLiteral("selectionHint")) != nullptr;
            });
            QObject *hintNow = findByName(root, QStringLiteral("selectionHint"));
            const QString hintText = hintNow ? hintNow->property("text").toString() : QString();
            check("overlay_selection_hint_visible",
                  hintShown && hintNow
                      && hintText == QStringLiteral("Click and drag to make a selection.")
                      && hintLoader->property("visible").toBool(),
                  QStringLiteral("shown=%1 text=[%2] visible=%3 opacity=%4")
                      .arg(hintShown).arg(hintText)
                      .arg(hintLoader->property("visible").toBool())
                      .arg(hintLoader->property("opacity").toDouble()));
            check("overlay_handles_hidden_empty",
                  countVisibleClass(root, QStringLiteral("Handle")) == 0,
                  QString::number(countVisibleClass(root, QStringLiteral("Handle"))));
            QTest::mouseMove(&window, QPoint(-10, -10), 5);
            pump(4);
            const bool idleHoverCleared = waitFor([&]() {
                return !root->property("containsMouse").toBool()
                    && !screensRectItem->property("allowToolbars").toBool();
            });
            QTest::mouseMove(&window, QPoint(400, 400), 5);
            const bool allowHoverTrue = waitFor([&]() {
                return root->property("containsMouse").toBool()
                    && screensRectItem->property("allowToolbars").toBool();
            });
            check("overlay_allow_toolbars_empty_hover",
                  idleHoverCleared && allowHoverTrue,
                  QStringLiteral("idleCleared=%1 hover=%2 containsMouse=%3")
                      .arg(idleHoverCleared).arg(allowHoverTrue)
                      .arg(root->property("containsMouse").toBool()));

            // OVL-05/18/26: durante o arraste as alças somem, as barras ficam
            // bloqueadas e o label de tamanho mostra o raw size físico.
            window.sendMousePress(QPointF(100, 100), Qt::LeftButton);
            window.sendMouseMove(QPointF(300, 250), Qt::LeftButton);
            pump(4);
            const bool dragging = editor->getDragLocation() != 0;
            const int handlesDuringDrag = countVisibleClass(root, QStringLiteral("Handle"));
            const bool dragLabelVisible = waitFor([&]() {
                QObject *label = findByName(root, QStringLiteral("dragSizeLabel"));
                return label && label->property("visible").toBool()
                    && label->property("size").toSizeF() == QSizeF(201, 151);
            });
            QObject *dragSizeLabel = findByName(root, QStringLiteral("dragSizeLabel"));
            check("overlay_handles_hidden_while_dragging",
                  dragging && handlesDuringDrag == 0,
                  QStringLiteral("drag=%1 handles=%2").arg(dragging).arg(handlesDuringDrag));
            check("overlay_allow_toolbars_false_while_dragging",
                  !screensRectItem->property("allowToolbars").toBool(),
                  QString::number(screensRectItem->property("allowToolbars").toBool()));
            check("overlay_drag_size_label_raw",
                  dragLabelVisible && dragSizeLabel
                      && dragSizeLabel->property("text").toString() == QStringLiteral("201×151"),
                  QStringLiteral("visible=%1 text=[%2] size=%3x%4")
                      .arg(dragLabelVisible)
                      .arg(dragSizeLabel ? dragSizeLabel->property("text").toString() : QString())
                      .arg(dragSizeLabel ? dragSizeLabel->property("size").toSizeF().width() : -1)
                      .arg(dragSizeLabel ? dragSizeLabel->property("size").toSizeF().height() : -1));
            window.sendMouseRelease(QPointF(300, 250), Qt::LeftButton);
            pump(4);

            const bool handlesShown = waitFor([&]() {
                return countVisibleClass(root, QStringLiteral("Handle")) == 8;
            });
            check("overlay_eight_handles_visible_after_drag",
                  handlesShown && countVisibleClass(root, QStringLiteral("Handle")) == 8,
                  QString::number(countVisibleClass(root, QStringLiteral("Handle"))));

            // OVL-03/04: máscara 0.5 com 4 overlays; contorno tracejado ativo com
            // stroke dpr e cor de destaque; ferramenta não-NoTool desliga.
            const bool maskSelected = waitFor([&]() {
                return near(topOverlay->property("opacity").toDouble(), 0.5);
            });
            check("overlay_mask_half_selected_four_rects",
                  maskSelected && colorProperty(topOverlay, "color") == QColor(Qt::black)
                      && bottomOverlay->property("visible").toBool()
                      && leftOverlay->property("visible").toBool()
                      && rightOverlay->property("visible").toBool(),
                  QStringLiteral("opacity=%1 bottom=%2 left=%3 right=%4")
                      .arg(topOverlay->property("opacity").toDouble())
                      .arg(bottomOverlay->property("visible").toBool())
                      .arg(leftOverlay->property("visible").toBool())
                      .arg(rightOverlay->property("visible").toBool()));
            settings->setProperty("useLightMaskColor", true);
            pump(4);
            const bool lightMaskOk = colorProperty(topOverlay, "color") == QColor(Qt::white)
                && colorProperty(bottomOverlay, "color") == QColor(Qt::white)
                && colorProperty(leftOverlay, "color") == QColor(Qt::white)
                && colorProperty(rightOverlay, "color") == QColor(Qt::white);
            check("overlay_mask_light_color_white", lightMaskOk,
                  colorProperty(topOverlay, "color").name());
            settings->setProperty("useLightMaskColor", false);
            pump(3);
            const QRectF viewport = root->property("viewportRect").toRectF();
            const QRectF selNow(selection->getX(), selection->getY(),
                                selection->getWidth(), selection->getHeight());
            const QColor highlight = QGuiApplication::palette().color(QPalette::Active, QPalette::Highlight);
            const bool outlineOk =
                selectionRectangle->property("visible").toBool()
                && selectionRectangle->property("enabled").toBool()
                && approx(selectionRectangle->property("strokeWidth").toDouble(), 1.0, 0.01)
                && approx(selectionRectangle->property("x").toDouble(), selNow.x() - viewport.x() - 1.0)
                && approx(selectionRectangle->property("y").toDouble(), selNow.y() - viewport.y() - 1.0)
                && approx(selectionRectangle->property("width").toDouble(), selNow.width() + 2.0)
                && approx(selectionRectangle->property("height").toDouble(), selNow.height() + 2.0)
                && colorProperty(selectionRectangle, "strokeColor") == highlight
                && selectionRectangle->property("dashSvgPath").toString().isEmpty();
            check("overlay_dashed_outline_active_dpr", outlineOk,
                  QStringLiteral("visible=%1 enabled=%2 stroke=%3 geom=%4,%5 %6x%7 sel=%8,%9 %10x%11 color=%12/%13")
                      .arg(selectionRectangle->property("visible").toBool())
                      .arg(selectionRectangle->property("enabled").toBool())
                      .arg(selectionRectangle->property("strokeWidth").toDouble())
                      .arg(selectionRectangle->property("x").toDouble())
                      .arg(selectionRectangle->property("y").toDouble())
                      .arg(selectionRectangle->property("width").toDouble())
                      .arg(selectionRectangle->property("height").toDouble())
                      .arg(selNow.x()).arg(selNow.y()).arg(selNow.width()).arg(selNow.height())
                      .arg(colorProperty(selectionRectangle, "strokeColor").name(), highlight.name()));
            QObject *documentObject = root->property("document").value<QObject *>();
            QObject *toolObject = documentObject ? documentObject->property("tool").value<QObject *>()
                                                 : nullptr;
            bool outlineInactiveOk = false;
            if (toolObject) {
                toolObject->setProperty("type", 3); // FreehandTool
                pump(3);
                const bool disabled = !selectionRectangle->property("enabled").toBool();
                const bool whiteStroke = colorProperty(selectionRectangle, "strokeColor") == QColor(Qt::white);
                settings->setProperty("useLightMaskColor", true);
                pump(3);
                const bool blackStroke = colorProperty(selectionRectangle, "strokeColor") == QColor(Qt::black);
                settings->setProperty("useLightMaskColor", false);
                toolObject->setProperty("type", 0);
                pump(3);
                outlineInactiveOk = disabled && whiteStroke && blackStroke;
            }
            check("overlay_dashed_outline_inactive_tool_colors", outlineInactiveOk,
                  QStringLiteral("tool=%1").arg(toolObject != nullptr));

            // OVL-19: dica some quando há seleção.
            const bool hintHidden = waitFor([&]() {
                return hintLoader->property("opacity").toDouble() < 0.05;
            });
            check("overlay_selection_hint_hidden_with_selection",
                  hintHidden && !hintLoader->property("visible").toBool(),
                  QStringLiteral("opacity=%1 visible=%2")
                      .arg(hintLoader->property("opacity").toDouble())
                      .arg(hintLoader->property("visible").toBool()));

            // OVL-26/21/22: barras permitidas com seleção; main toolbar com menus e
            // finalizer com ações de imagem (Accept/Cancel/Save/SaveAs/Copy/OCR/Export).
            editor->setSelectionRect(100, 100, 201, 151);
            pump(5);
            const bool allowSelected = waitFor([&]() {
                return screensRectItem->property("allowToolbars").toBool()
                    && mainToolBar->property("opacity").toDouble() > 0.9;
            });
            const bool finalizerLoaded = waitFor([&]() {
                QObject *bar = findByName(root, QStringLiteral("finalizerToolBar"));
                return bar && bar->property("visible").toBool()
                    && bar->property("opacity").toDouble() > 0.9;
            });
            QObject *ftb = findByName(root, QStringLiteral("finalizerToolBar"));
            const QStringList mainTexts = textsIn(mainToolBar);
            const QStringList finalTexts = textsIn(ftb);
            const bool mainMenusOk = mainTexts.contains(QStringLiteral("New Screenshot"))
                && mainTexts.contains(QStringLiteral("New Recording"))
                && mainTexts.contains(QStringLiteral("Options"));
            const bool finalActionsOk = finalTexts.contains(QStringLiteral("Accept"))
                && finalTexts.contains(QStringLiteral("Cancel"))
                && finalTexts.contains(QStringLiteral("Save"))
                && finalTexts.contains(QStringLiteral("Save As…"))
                && finalTexts.contains(QStringLiteral("Copy"))
                && finalTexts.contains(QStringLiteral("Extract Text"))
                && finalTexts.contains(QStringLiteral("Export"));
            check("overlay_toolbars_allowed_with_selection",
                  allowSelected && finalizerLoaded && mainMenusOk && finalActionsOk,
                  QStringLiteral("allow=%1 finalizer=%2 main=[%3] final=[%4] finalizerLoaded=%5 vis=%6 op=%7")
                      .arg(allowSelected).arg(ftb != nullptr)
                      .arg(mainTexts.join(QStringLiteral(",")))
                      .arg(finalTexts.join(QStringLiteral(",")))
                      .arg(finalizerLoaded)
                      .arg(ftb ? ftb->property("visible").toBool() : false)
                      .arg(ftb ? ftb->property("opacity").toDouble() : -1.0));

            // OVL-27: posição das barras dentro do viewport, sem colidir com alças;
            // seleção junto à borda inferior inverte o finalizer para cima.
            auto globalRect = [&](QObject *item) { return sceneRect(item); };
            const QRectF mainRect = globalRect(mainToolBar);
            const bool mainPositionOk = mainRect.left() >= viewport.left() - 1.5
                && mainRect.right() <= viewport.right() + 1.5
                && mainRect.top() >= viewport.top() - 1.5
                && mainRect.bottom() <= viewport.bottom() + 1.5;
            const QRectF handles = editor->getHandlesRect();
            const QRectF finalRect = ftb ? globalRect(ftb) : QRectF();
            const bool finalizerBelow = ftb && !finalRect.intersects(handles)
                && finalRect.top() >= handles.bottom() - 1.5
                && finalRect.bottom() <= viewport.bottom() + 1.5;
            check("overlay_toolbar_autoposition_main_and_finalizer",
                  mainPositionOk && finalizerBelow,
                  QStringLiteral("viewport=%1,%2 %3x%4 main=%5,%6 %7x%8 final=%9,%10 %11x%12 handles=%13,%14 %15x%16")
                      .arg(viewport.x()).arg(viewport.y()).arg(viewport.width()).arg(viewport.height())
                      .arg(mainRect.x()).arg(mainRect.y()).arg(mainRect.width()).arg(mainRect.height())
                      .arg(finalRect.x()).arg(finalRect.y()).arg(finalRect.width()).arg(finalRect.height())
                      .arg(handles.x()).arg(handles.y()).arg(handles.width()).arg(handles.height()));
            const qreal bottomY = screensRect.y() + screensRect.height() - 90;
            editor->setSelectionRect(50, bottomY, 200, 70);
            pump(5);
            bool flipped = false;
            QString flipDetail;
            if (QObject *bar = findByName(root, QStringLiteral("finalizerToolBar"))) {
                const QRectF bottomHandles = editor->getHandlesRect();
                const QRectF bottomFinal = globalRect(bar);
                const int valignment = bar->property("valignment").toInt();
                const QRectF selBottom = selection->getRect();
                flipped = (valignment & Qt::AlignTop)
                    && !bottomFinal.isEmpty()
                    && bottomFinal.top() >= viewport.top() - 1.5
                    && bottomFinal.bottom() <= viewport.bottom() + 1.5
                    && bottomFinal.bottom() <= selBottom.bottom() + 1.5
                    && bottomFinal.height() > 0;
                flipDetail = QStringLiteral("valign=%1 final=%2,%3 %4x%5 handles=%6,%7 %8x%9 selBottom=%10")
                    .arg(valignment)
                    .arg(bottomFinal.x()).arg(bottomFinal.y())
                    .arg(bottomFinal.width()).arg(bottomFinal.height())
                    .arg(bottomHandles.x()).arg(bottomHandles.y())
                    .arg(bottomHandles.width()).arg(bottomHandles.height())
                    .arg(selBottom.bottom());
            } else {
                flipDetail = QStringLiteral("missing finalizer");
            }
            check("overlay_toolbar_finalizer_flips_near_bottom", flipped, flipDetail);
            // Colisão da main toolbar com a seleção/alças: opacity some.
            editor->setSelectionRect(30, 640, 600, 120);
            pump(5);
            const bool mainHiddenOnCollision = waitFor([&]() {
                return mainToolBar->property("opacity").toDouble() < 0.1
                    && findByName(root, QStringLiteral("finalizerToolBar")) != nullptr;
            });
            check("overlay_toolbar_main_hides_on_collision", mainHiddenOnCollision,
                  QStringLiteral("mainOpacity=%1").arg(mainToolBar->property("opacity").toDouble()));
            editor->setSelectionRect(100, 100, 201, 151);
            pump(4);

            // OVL-17: lupa com Shift, modos Never/Always e posição limitada ao screensRect.
            editor->hoverMove(150, 150);
            pump(3);
            window.sendKeyPress(Qt::Key_Shift, Qt::ShiftModifier);
            pump(4);
            const bool shiftMagnifier = editor->getShowMagnifier();
            QObject *magnifierLoader = findByName(root, QStringLiteral("magnifierLoader"));
            const bool magnifierVisible = waitFor([&]() {
                return magnifierLoader && magnifierLoader->property("visible").toBool()
                    && magnifierLoader->property("item").value<QObject *>() != nullptr;
            });
            bool magnifierBounded = false;
            if (magnifierLoader) {
                const QRectF mr = rectProperty(magnifierLoader);
                magnifierBounded = mr.left() >= screensRect.left() - 1.5
                    && mr.top() >= screensRect.top() - 1.5
                    && mr.right() <= screensRect.right() + 1.5
                    && mr.bottom() <= screensRect.bottom() + 1.5;
            }
            window.sendKeyRelease(Qt::Key_Shift, Qt::ShiftModifier);
            pump(4);
            check("overlay_magnifier_shift_and_bounds",
                  shiftMagnifier && magnifierVisible && magnifierBounded
                      && !editor->getShowMagnifier(),
                  QStringLiteral("shown=%1 visible=%2 bounded=%3 after=%4")
                      .arg(shiftMagnifier).arg(magnifierVisible).arg(magnifierBounded)
                      .arg(editor->getShowMagnifier()));
            settings->setProperty("showMagnifier", 0); // Never
            pump(2);
            window.sendKeyPress(Qt::Key_Shift, Qt::ShiftModifier);
            pump(3);
            const bool neverHides = !editor->getShowMagnifier();
            window.sendKeyRelease(Qt::Key_Shift, Qt::ShiftModifier);
            pump(2);
            settings->setProperty("showMagnifier", 1); // Always
            pump(2);
            window.sendKeyPress(Qt::Key_Shift, Qt::ShiftModifier);
            pump(3);
            window.sendKeyRelease(Qt::Key_Shift, Qt::ShiftModifier);
            pump(3);
            const bool alwaysShows = editor->getShowMagnifier();
            settings->setProperty("showMagnifier", 2); // ShiftHeld
            pump(2);
            editor->setSelectionRect(100, 100, 201, 151);
            pump(3);
            check("overlay_magnifier_never_always_modes",
                  neverHides && alwaysShows,
                  QStringLiteral("neverHides=%1 alwaysShows=%2").arg(neverHides).arg(alwaysShows));

            // OVL-23/24: barra de anotações com 13 ferramentas (Crop→None) e barra
            // de opções ancorada quando a ferramenta tem opções.
            QObject *annotationsBar = findByName(root, QStringLiteral("annotationsToolBar"));
            const bool annotationsLoaded = waitFor([&]() {
                return annotationsBar && annotationsBar->property("visible").toBool();
            });
            int toolButtons = 0;
            if (annotationsBar) {
                for (QObject *object : annotationsBar->findChildren<QObject *>()) {
                    if (object->metaObject()->indexOfSignal("clicked()") >= 0
                        && object->property("text").isValid()
                        && !object->property("text").toString().isEmpty()) {
                        ++toolButtons;
                    }
                }
            }
            QObject *lineButton = findButton(annotationsBar, QStringLiteral("Line"));
            const bool lineClicked = lineButton
                && QMetaObject::invokeMethod(lineButton, "clicked", Qt::DirectConnection);
            pump(5);
            QObject *optionsLoader = findByName(root, QStringLiteral("optionsToolBarLoader"));
            const bool optionsShown = waitFor([&]() {
                return optionsLoader && optionsLoader->property("opacity").toDouble() > 0.9
                    && findByName(root, QStringLiteral("optionsToolBar")) != nullptr;
            });
            QObject *optionsBar = findByName(root, QStringLiteral("optionsToolBar"));
            bool optionsAnchored = false;
            if (optionsBar && annotationsBar) {
                const QRectF ab = sceneRect(annotationsBar);
                const QRectF ob = sceneRect(optionsBar);
                optionsAnchored = !ab.isEmpty() && !ob.isEmpty()
                    && ob.left() >= ab.left() - 1.5 && ob.right() <= ab.right() + 1.5
                    && (ob.bottom() <= ab.top() + 2.0 || ob.top() >= ab.bottom() - 2.0);
            }
            QObject *cropButton2 = findButton(annotationsBar, QStringLiteral("Crop"));
            const bool cropClicked = cropButton2
                && QMetaObject::invokeMethod(cropButton2, "clicked", Qt::DirectConnection);
            pump(4);
            const bool optionsHidden = waitFor([&]() {
                return optionsLoader && optionsLoader->property("opacity").toDouble() < 0.05;
            });
            check("overlay_annotations_toolbar_and_options_anchor",
                  annotationsLoaded && toolButtons >= 12 && lineClicked && optionsShown
                      && optionsAnchored && cropClicked && optionsHidden,
                  QStringLiteral("bar=%1 buttons=%2 line=%3 options=%4 anchored=%5 crop=%6 hidden=%7")
                      .arg(annotationsLoaded).arg(toolButtons).arg(lineClicked)
                      .arg(optionsShown).arg(optionsAnchored).arg(cropClicked).arg(optionsHidden));

            // OVL-21/22/30: barra de vídeo (Record/Cancel) e ações da barra de
            // imagem disparam os actions corretos (Accept/Save/SaveAs/Copy).
            editor->setSelectionRect(0, 0, 0, 0);
            pump(5);
            const bool mainImageActionsOk = waitFor([&]() {
                return hasVisibleButtonText(mainToolBar, QStringLiteral("Accept"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Save"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Save As…"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Copy"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Extract Text"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Export"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("New Screenshot"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Options"));
            });
            check("overlay_main_toolbar_image_actions", mainImageActionsOk,
                  QStringLiteral("accept=%1 save=%2 export=%3 ocr=%4")
                      .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Accept")))
                      .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Save")))
                      .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Export")))
                      .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Extract Text"))));
            core->setProperty("videoMode", true);
            pump(5);
            const bool videoToolbarOk = waitFor([&]() {
                return hasVisibleButtonText(mainToolBar, QStringLiteral("Record"))
                    && hasVisibleButtonText(mainToolBar, QStringLiteral("Cancel"))
                    && !hasVisibleButtonText(mainToolBar, QStringLiteral("Save"))
                    && !hasVisibleButtonText(mainToolBar, QStringLiteral("Accept"));
            });
            const QString videoDetail = QStringLiteral("record=%1 cancel=%2 save=%3 accept=%4")
                .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Record")))
                .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Cancel")))
                .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Save")))
                .arg(hasVisibleButtonText(mainToolBar, QStringLiteral("Accept")));
            core->setProperty("videoMode", false);
            pump(5);
            check("overlay_video_toolbar_record_cancel", videoToolbarOk, videoDetail);
            // OVL-29: durante gravação de região o contorno tracejado permanece,
            // as barras somem, a máscara fica transparente e o overlay não
            // recebe input (root.enabled=false + videoPlatform.isRecording).
            {
                QObject *videoPlatform = core->property("videoPlatform").value<QObject *>();
                QObject *ftbLoader = findByName(root, QStringLiteral("finalizerToolBarLoader"));
                QObject *atbLoader = findByName(root, QStringLiteral("annotationsToolBarLoader"));
                QObject *atb = findByName(root, QStringLiteral("annotationsToolBar"));
                editor->setSelectionRect(100, 100, 201, 151);
                core->setProperty("videoMode", true);
                QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                          Q_ARG(bool, true));
                const bool startInvoked = QMetaObject::invokeMethod(
                    core, "startRecording", Qt::DirectConnection,
                    Q_ARG(int, 1), Q_ARG(bool, false));
                QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
                const bool recordingStarted = startInvoked && waitFor([&]() {
                    return videoPlatform && videoPlatform->property("isRecording").toBool();
                });
                pump(8);
                const bool masksTransparent = waitFor([&]() {
                    return near(topOverlay->property("opacity").toDouble(), 0.0)
                        && near(bottomOverlay->property("opacity").toDouble(), 0.0)
                        && near(leftOverlay->property("opacity").toDouble(), 0.0)
                        && near(rightOverlay->property("opacity").toDouble(), 0.0);
                });
                const bool barsHidden = waitFor([&]() {
                    return !screensRectItem->property("allowToolbars").toBool()
                        && mainToolBar && !mainToolBar->property("visible").toBool()
                        && ftbLoader && !ftbLoader->property("visible").toBool()
                        && atbLoader && (!atb || !atb->property("visible").toBool()
                                         || near(atb->property("opacity").toDouble(), 0.0))
                        && hintLoader && !hintLoader->property("visible").toBool();
                });
                const QString dashPath =
                    selectionRectangle ? selectionRectangle->property("dashSvgPath").toString()
                                       : QString();
                const QColor dashColor =
                    selectionRectangle
                        ? selectionRectangle->property("dashColor").value<QColor>()
                        : QColor();
                const QColor expectedBase =
                    QGuiApplication::palette().color(QPalette::Active, QPalette::Base);
                check("overlay_recording_dashed_outline_and_bars_hidden",
                      recordingStarted && masksTransparent && barsHidden
                          && !root->property("enabled").toBool()
                          && selectionRectangle
                          && selectionRectangle->property("visible").toBool()
                          && !dashPath.isEmpty()
                          && dashColor == expectedBase
                          && selectionRectangle->property("width").toDouble() > 0
                          && selectionRectangle->property("height").toDouble() > 0,
                      QStringLiteral("rec=%1 masks=%2 bars=%3 enabled=%4 dashed=%5 dashLen=%6 color=%7/%8 w=%9")
                          .arg(recordingStarted).arg(masksTransparent).arg(barsHidden)
                          .arg(root->property("enabled").toBool())
                          .arg(selectionRectangle
                                   ? selectionRectangle->property("visible").toBool()
                                   : false)
                          .arg(dashPath.size())
                          .arg(dashColor.name(), expectedBase.name())
                          .arg(selectionRectangle
                                   ? selectionRectangle->property("width").toDouble()
                                   : -1.0));
                QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                          Q_ARG(bool, false));
                core->setProperty("videoMode", false);
                editor->setSelectionRect(0, 0, 0, 0);
                pump(6);
            }

            auto triggerOverlayAction = [&](const QString &text, int expectedActions) {
                editor->setSelectionRect(100, 100, 201, 151);
                pump(5);
                QObject *bar = findByName(root, QStringLiteral("finalizerToolBar"));
                QObject *button = findButton(bar, text);
                const int beforeCount = window.acceptedCount();
                const bool invoked = triggerActionButton(button);
                pump(5);
                const bool ok = invoked && window.acceptedCount() == beforeCount + 1
                    && window.lastAcceptedActions() == expectedActions;
                editor->setSelectionRect(0, 0, 0, 0);
                pump(3);
                return ok;
            };
            const bool acceptActionOk = triggerOverlayAction(QStringLiteral("Accept"), 0);
            const bool saveActionOk = triggerOverlayAction(QStringLiteral("Save"), 1 | 16);
            const bool saveAsActionOk = triggerOverlayAction(QStringLiteral("Save As…"), 2 | 16);
            const bool copyActionOk = triggerOverlayAction(QStringLiteral("Copy"), 4 | 16);
            check("overlay_toolbar_actions_trigger",
                  acceptActionOk && saveActionOk && saveAsActionOk && copyActionOk,
                  QStringLiteral("accept=%1 save=%2 saveAs=%3 copy=%4")
                      .arg(acceptActionOk).arg(saveActionOk).arg(saveAsActionOk).arg(copyActionOk));

            // OVL-25: arrastar barra flutuante lembra posição e sobe z-order.
            editor->setSelectionRect(100, 100, 201, 151);
            pump(5);
            waitFor([&]() { return mainToolBar->property("width").toDouble() < 450.0; });
            const QRectF mainBefore = globalRect(mainToolBar);
            const QPoint dragFrom(qRound(mainBefore.left() + 4), qRound(mainBefore.center().y()));
            const QPoint dragTo = dragFrom + QPoint(24, -18);
            QTest::mousePress(&window, Qt::LeftButton, Qt::NoModifier, dragFrom, 5);
            QTest::mouseMove(&window, dragFrom + QPoint(8, -6), 5);
            QTest::mouseMove(&window, dragTo, 5);
            QTest::mouseRelease(&window, Qt::LeftButton, Qt::NoModifier, dragTo, 5);
            pump(5);
            const QRectF mainAfter = globalRect(mainToolBar);
            const bool dragMoved = mainToolBar->property("rememberPosition").toBool()
                && std::abs(mainAfter.x() - mainBefore.x()) > 4.0
                && mainToolBar->property("z").toInt() == 2;
            QObject *atbLoader = findByName(root, QStringLiteral("annotationsToolBarLoader"));
            const bool zOrderOk = !atbLoader || (atbLoader->property("z").toInt() <= 2);
            check("overlay_toolbar_drag_remembers_position_and_z",
                  dragMoved && zOrderOk,
                  QStringLiteral("remember=%1 before=%2,%3 after=%4,%5 z=%6")
                      .arg(mainToolBar->property("rememberPosition").toBool())
                      .arg(mainBefore.x()).arg(mainBefore.y())
                      .arg(mainAfter.x()).arg(mainAfter.y())
                      .arg(mainToolBar->property("z").toInt()));
            mainToolBar->setProperty("rememberPosition", false);
            pump(5);

            // OVL-37: LayoutMirroring segue layoutDirection RTL/LTR.
            QQmlContext *rootContext = QQmlEngine::contextForObject(root);
            QQmlExpression mirrorExpr(rootContext, root,
                                      QStringLiteral("LayoutMirroring.enabled"));
            const QVariant mirrorLtr = mirrorExpr.evaluate();
            QGuiApplication::setLayoutDirection(Qt::RightToLeft);
            pump(5);
            const QVariant mirrorRtl = mirrorExpr.evaluate();
            bool gridMirrored = false;
            for (QObject *object : root->findChildren<QObject *>()) {
                if (QString::fromLatin1(object->metaObject()->className())
                        .contains(QStringLiteral("ButtonGrid"))
                    && object->property("mirrored").toBool()) {
                    gridMirrored = true;
                    break;
                }
            }
            QGuiApplication::setLayoutDirection(Qt::LeftToRight);
            pump(4);
            check("overlay_rtl_mirroring",
                  !mirrorExpr.hasError() && !mirrorLtr.toBool() && mirrorRtl.toBool()
                      && gridMirrored,
                  QStringLiteral("ltr=%1 rtl=%2 grids=%3 err=%4")
                      .arg(mirrorLtr.toString(), mirrorRtl.toString())
                      .arg(gridMirrored).arg(mirrorExpr.error().toString()));

            // OVL-31/32: cancelar fecha a janela sem afetar um viewer anterior;
            // Escape/Preferences/Ctrl+N/F1 seguem os atalhos do SpectacleWindow.
            {
                CaptureWindow tempViewer;
                const bool viewerLoaded = tempViewer.loadViewer();
                tempViewer.show();
                pump(5);
                const QString viewerTitle = tempViewer.title();
                CaptureWindow tempOverlay;
                const bool overlayLoaded = tempOverlay.loadOverlay();
                tempOverlay.show();
                pump(5);
                tempOverlay.cancel();
                pump(4);
                check("overlay_cancel_keeps_previous_viewer",
                      viewerLoaded && overlayLoaded && !tempOverlay.isVisible()
                          && tempViewer.isVisible() && tempViewer.title() == viewerTitle
                          && tempOverlay.title() == QStringLiteral("Unsaved*"),
                      QStringLiteral("viewer=%1/%2 overlay=%3 tempVisible=%4/%5 titles=[%6]/[%7]")
                          .arg(viewerLoaded).arg(tempViewer.isVisible()).arg(overlayLoaded)
                          .arg(tempOverlay.isVisible()).arg(tempViewer.isVisible())
                          .arg(tempOverlay.title(), tempViewer.title()));
                tempViewer.close();
                pump(3);

                CaptureWindow escWindow;
                const bool escLoaded = escWindow.loadOverlay();
                escWindow.show();
                pump(5);
                clickKeyOnWindow(&escWindow, Qt::Key_Escape);
                pump(5);
                check("overlay_escape_closes_capture_window",
                      escLoaded && !escWindow.isVisible(),
                      QStringLiteral("loaded=%1 visible=%2").arg(escLoaded).arg(escWindow.isVisible()));
            }
            // Atalhos Ctrl+N e F1 (logados no stderr) e Preferences.
            QStringList shortcutKeys;
            for (QShortcut *shortcut : window.findChildren<QShortcut *>()) {
                shortcutKeys.append(shortcut->key().toString());
            }
            const bool shortcutsRegistered =
                shortcutKeys.contains(QKeySequence(QKeySequence::Save).toString())
                && shortcutKeys.contains(QKeySequence(QKeySequence::SaveAs).toString())
                && shortcutKeys.contains(QKeySequence(QKeySequence::Copy).toString())
                && shortcutKeys.contains(QKeySequence(QKeySequence::Print).toString());
            check("overlay_window_shortcuts_registered", shortcutsRegistered,
                  shortcutKeys.join(QStringLiteral(",")));
            clickKeyOnWindow(&window, Qt::Key_N, Qt::ControlModifier);
            pump(4);
            clickKeyOnWindow(&window, Qt::Key_F1);
            pump(4);
            const QKeySequence prefsSeq(QKeySequence::Preferences);
            clickKeyOnWindow(&window, Qt::Key_Comma,
                             Qt::ControlModifier | Qt::ShiftModifier);
            pump(6);
            QWindow *prefsWindow = nullptr;
            for (QWindow *top : QGuiApplication::topLevelWindows()) {
                if (top != &window && top->title().contains(QStringLiteral("Configure Spectacle"))) {
                    prefsWindow = top;
                }
            }
            QStringList topTitles;
            for (QWindow *top : QGuiApplication::topLevelWindows()) {
                topTitles.append(top->title());
            }
            check("overlay_preferences_shortcut_opens_dialog", prefsWindow != nullptr,
                  QStringLiteral("title=%1 seq=[%2] tops=[%3]")
                      .arg(prefsWindow ? prefsWindow->title() : QStringLiteral("missing"),
                           prefsSeq.toString(), topTitles.join(QStringLiteral("|"))));
            if (prefsWindow) {
                prefsWindow->close();
                pump(3);
            }

            // Restaura defaults para os testes de multi-tela.
            settings->setProperty("useLightMaskColor", false);
            settings->setProperty("showMagnifier", 2);
            settings->setProperty("rememberSelectionRect", 2);
            editor->setSelectionRect(0, 0, 0, 0);
            pump(3);
        }
    }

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
    // OVL-01: filtro de telas por interseção com a imagem (modo imagem) e
    // todas as telas em modo vídeo; OVL-28: preparação das overlays para
    // gravação (input transparente, always-on-top, LayerShell overlay).
    {
        const QList<QRectF> logicalScreens = {
            QRectF(0, 0, 1280, 720),
            QRectF(1280, 0, 1280, 720),
            QRectF(2560, 0, 1280, 720),
        };
        const QList<int> allScreens =
            CaptureWindow::screenIndexesForCapture(logicalScreens, QRectF(), false);
        const QList<int> partial =
            CaptureWindow::screenIndexesForCapture(logicalScreens, QRectF(1000, 0, 1500, 720), false);
        const QList<int> onlyFirst =
            CaptureWindow::screenIndexesForCapture(logicalScreens, QRectF(0, 0, 1280, 720), false);
        const QList<int> videoAll =
            CaptureWindow::screenIndexesForCapture(logicalScreens, QRectF(0, 0, 1280, 720), true);
        const QList<int> expectedAll = {0, 1, 2};
        const QList<int> expectedPartial = {0, 1};
        const QList<int> expectedFirst = {0};
        check("overlay_screen_filter_image_and_video",
              allScreens == expectedAll && partial == expectedPartial
                  && onlyFirst == expectedFirst && videoAll == expectedAll
                  && !CaptureWindow::logicalScreenGeometry(window.screenToFollow()).isEmpty(),
              QStringLiteral("all=%1 partial=%2 first=%3 video=%4")
                  .arg(allScreens.size()).arg(partial.size())
                  .arg(onlyFirst.size()).arg(videoAll.size()));

        int prepared = 0;
        bool preparedVisible = false;
        bool preparedFlags = false;
        bool preparedLayer = false;
        {
            CaptureWindow recordingOverlay;
            const bool secondLoaded = recordingOverlay.loadOverlay();
            recordingOverlay.show();
            pump(5);
            CaptureWindow::setVisibilityForAll(QWindow::FullScreen);
            pump(5);
            prepared = CaptureWindow::prepareRecordingOverlays();
            pump(8);
            preparedVisible = window.isVisible() && recordingOverlay.isVisible()
                && window.windowStates().testFlag(Qt::WindowFullScreen)
                && recordingOverlay.windowStates().testFlag(Qt::WindowFullScreen);
            auto flagsOk = [](CaptureWindow *w) {
                return w->flags().testFlag(Qt::WindowTransparentForInput)
                    && w->flags().testFlag(Qt::WindowStaysOnTopHint)
                    && w->flags().testFlag(Qt::FramelessWindowHint)
                    && w->flags().testFlag(Qt::NoDropShadowWindowHint)
                    && w->flags().testFlag(Qt::ExpandedClientAreaHint);
            };
            preparedFlags = secondLoaded && window.isRecordingOverlay()
                && recordingOverlay.isRecordingOverlay()
                && flagsOk(&window) && flagsOk(&recordingOverlay);
            auto layerOk = [](CaptureWindow *w) {
                return w->recordingOverlayCloseOnDismissed()
                    && w->recordingOverlayLayer() == 3
                    && w->recordingOverlayAnchors() == (1 | 2 | 4 | 8)
                    && w->recordingOverlayExclusiveZone() == -1
                    && w->recordingOverlayKeyboardInteractivity() == 0
                    && w->screenToFollow() != nullptr;
            };
            preparedLayer = layerOk(&window) && layerOk(&recordingOverlay)
                && window.screenToFollow() == recordingOverlay.screenToFollow();
#ifdef SPECTACLE_QT_LAYERSHELLQT
            auto actualLayerOk = [](CaptureWindow *w) {
                auto *layerWindow = LayerShellQt::Window::get(w);
                return layerWindow
                    && layerWindow->closeOnDismissed()
                    && layerWindow->layer() == LayerShellQt::Window::LayerOverlay
                    && layerWindow->anchors()
                        == (LayerShellQt::Window::Anchors(LayerShellQt::Window::AnchorTop)
                            | LayerShellQt::Window::AnchorBottom
                            | LayerShellQt::Window::AnchorLeft
                            | LayerShellQt::Window::AnchorRight)
                    && layerWindow->exclusionZone() == -1
                    && layerWindow->keyboardInteractivity()
                        == LayerShellQt::Window::KeyboardInteractivityNone
                    && layerWindow->screen() == w->screenToFollow();
            };
            preparedLayer = preparedLayer && actualLayerOk(&window)
                && actualLayerOk(&recordingOverlay);
#endif
            recordingOverlay.close();
            pump(4);
        }
        check("overlay_recording_prepare_transparent_layer_config",
              prepared == 2 && preparedVisible && preparedFlags && preparedLayer,
              QStringLiteral("prepared=%1 visible=%2 flags=%3 layer=%4")
                  .arg(prepared).arg(preparedVisible).arg(preparedFlags).arg(preparedLayer));
    }
    if (QObject *settings = window.engine()->singletonInstance<QObject *>(
            QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"))) {
        settings->setProperty("rememberSelectionRect", 2);
    }

    qInfo().noquote() << "OVERLAY_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
