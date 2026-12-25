import QtQuick
import QtQuick.Controls as QQC
import org.kde.spectacle.private 1.0

QQC.ApplicationWindow {
    id: root
    visible: false
    width: 320
    height: 200

    property int pass: 0
    property int fail: 0
    property int rectSignals: 0
    property int acceptedSignals: 0
    property var acceptedRect: null
    property int acceptedActions: -1

    function check(name, cond, detail) {
        if (cond) {
            root.pass += 1
            console.log("SELECTION_TEST PASS " + name)
        } else {
            root.fail += 1
            console.log("SELECTION_TEST FAIL " + name + " detail=" + detail)
        }
    }

    Connections {
        target: SelectionEditor
        function onAccepted(rect, actions) {
            root.acceptedSignals += 1
            root.acceptedRect = rect
            root.acceptedActions = actions
        }
    }

    Connections {
        target: SelectionEditor.selection
        function onRectChanged() {
            root.rectSignals += 1
        }
    }

    Component.onCompleted: {
        console.log("SELECTION_TEST_ENUMS none=" + SelectionEditor.None
            + " follow=" + SelectionEditor.FollowMouse
            + " topLeft=" + SelectionEditor.TopLeft
            + " inside=" + SelectionEditor.Inside
            + " bottomRight=" + SelectionEditor.BottomRight)
        check("enum_values",
            SelectionEditor.None === 0 && SelectionEditor.FollowMouse === 1
            && SelectionEditor.TopLeft === 2 && SelectionEditor.Top === 3
            && SelectionEditor.TopRight === 4 && SelectionEditor.Left === 5
            && SelectionEditor.Inside === 6 && SelectionEditor.Right === 7
            && SelectionEditor.BottomLeft === 8 && SelectionEditor.Bottom === 9
            && SelectionEditor.BottomRight === 10, "enums")

        SelectionEditor.configureScreens(0, 0, 1000, 800, 1)
        check("screens_rect",
            SelectionEditor.screensRect.x === 0 && SelectionEditor.screensRect.y === 0
            && SelectionEditor.screensRect.width === 1000 && SelectionEditor.screensRect.height === 800,
            SelectionEditor.screensRect)
        check("dpr_1", SelectionEditor.devicePixelRatio === 1, SelectionEditor.devicePixelRatio)
        check("initial_empty", SelectionEditor.selection.empty === true, SelectionEditor.selection.empty)
        var initialRectSignals = root.rectSignals

        // Drag outside creates a selection (100,100) -> (300,250): 201x151 with devicePixel=1.
        SelectionEditor.mousePress(100, 100, 1, false)
        check("press_outside_drag", SelectionEditor.dragLocation === SelectionEditor.FollowMouse,
            SelectionEditor.dragLocation)
        check("mouse_pos_press",
            SelectionEditor.mousePosition.x === 100 && SelectionEditor.mousePosition.y === 100,
            SelectionEditor.mousePosition)
        SelectionEditor.mouseMove(300, 250)
        var s = SelectionEditor.selection
        check("drag_rect",
            s.x === 100 && s.y === 100 && s.width === 201 && s.height === 151,
            s.x + "," + s.y + " " + s.width + "x" + s.height)
        check("selection_empty_false", s.empty === false, s.empty)
        check("selection_edges",
            s.left === 100 && s.top === 100 && s.right === 301 && s.bottom === 251
            && s.horizontalCenter === 200.5 && s.verticalCenter === 175.5,
            s.left + "," + s.top + "," + s.right + "," + s.bottom + " c=" + s.horizontalCenter + "," + s.verticalCenter)
        check("selection_size",
            s.size.width === 201 && s.size.height === 151 && s.rect.width === 201 && s.rect.height === 151,
            s.size.width + "x" + s.size.height)
        check("selection_rect_signal_emitted", root.rectSignals > initialRectSignals,
            root.rectSignals + " vs " + initialRectSignals)
        check("handles_rect",
            SelectionEditor.handlesRect.x === 91 && SelectionEditor.handlesRect.y === 91
            && SelectionEditor.handlesRect.width === 219 && SelectionEditor.handlesRect.height === 169,
            SelectionEditor.handlesRect.x + "," + SelectionEditor.handlesRect.y + " "
            + SelectionEditor.handlesRect.width + "x" + SelectionEditor.handlesRect.height)
        SelectionEditor.mouseRelease(1)
        check("release_no_accept", root.acceptedSignals === 0, root.acceptedSignals)
        check("release_drag_none", SelectionEditor.dragLocation === SelectionEditor.None,
            SelectionEditor.dragLocation)

        // Double click inside accepts.
        SelectionEditor.mouseDoubleClick(1)
        check("double_click_accept", root.acceptedSignals === 1, root.acceptedSignals)
        check("accepted_rect",
            root.acceptedRect !== null && root.acceptedRect.x === 100 && root.acceptedRect.y === 100
            && root.acceptedRect.width === 201 && root.acceptedRect.height === 151,
            JSON.stringify(root.acceptedRect))
        check("accepted_actions_default", root.acceptedActions === 0, root.acceptedActions)

        // Release-to-capture comes from Settings (custom property write updates store).
        Settings.useReleaseToCapture = true
        SelectionEditor.setSelectionRect(0, 0, 0, 0)
        check("cleared", SelectionEditor.selection.empty === true, SelectionEditor.selection.empty)
        SelectionEditor.mousePress(10, 10, 1, false)
        SelectionEditor.mouseMove(60, 70)
        SelectionEditor.mouseRelease(1)
        check("release_to_capture_accept", root.acceptedSignals === 2, root.acceptedSignals)
        check("release_to_capture_rect",
            root.acceptedRect !== null && root.acceptedRect.x === 10 && root.acceptedRect.y === 10
            && root.acceptedRect.width === 51 && root.acceptedRect.height === 61,
            JSON.stringify(root.acceptedRect))
        Settings.useReleaseToCapture = false

        // C++ quirk: accept-on-release skips the else that re-enables arrow
        // keys; a normal inside press/release clears disableArrowKeys again.
        SelectionEditor.mousePress(20, 20, 1, false)
        SelectionEditor.mouseRelease(1)

        // Arrow keys: move, Shift step + magnifier, Alt resize.
        SelectionEditor.setSelectionRect(100, 100, 200, 150)
        SelectionEditor.keyPress(0x01000012, false, false) // Left
        check("arrow_left", SelectionEditor.selection.x === 85
            && SelectionEditor.magnifierLocation === SelectionEditor.Left
            && SelectionEditor.showMagnifier === false,
            SelectionEditor.selection.x + " mag=" + SelectionEditor.magnifierLocation + " show=" + SelectionEditor.showMagnifier)
        SelectionEditor.keyRelease(0x01000012)
        SelectionEditor.keyPress(0x01000012, true, false)
        check("arrow_shift_left", SelectionEditor.selection.x === 84
            && SelectionEditor.showMagnifier === true,
            SelectionEditor.selection.x + " show=" + SelectionEditor.showMagnifier)
        SelectionEditor.keyRelease(0x01000012)
        SelectionEditor.keyRelease(0x01000020) // Shift
        check("shift_release_hides_magnifier", SelectionEditor.showMagnifier === false,
            SelectionEditor.showMagnifier)
        SelectionEditor.keyPress(0x01000014, false, true) // Alt+Right
        check("alt_right_resize", SelectionEditor.selection.width === 215
            && SelectionEditor.magnifierLocation === SelectionEditor.BottomRight,
            SelectionEditor.selection.width + " mag=" + SelectionEditor.magnifierLocation)
        SelectionEditor.keyRelease(0x01000014)
        SelectionEditor.keyPress(0x01000013, false, false) // Up
        check("arrow_up", SelectionEditor.selection.y === 85, SelectionEditor.selection.y)
        SelectionEditor.keyRelease(0x01000013)

        // Right click clears selection and starts an Outside drag.
        SelectionEditor.setSelectionRect(100, 100, 200, 150)
        SelectionEditor.mousePress(200, 175, 2, false)
        check("right_click_clears", SelectionEditor.selection.empty === true
            && SelectionEditor.dragLocation === SelectionEditor.FollowMouse,
            SelectionEditor.selection.empty + " loc=" + SelectionEditor.dragLocation)
        SelectionEditor.mouseRelease(2)

        // Return accepts empty selection as the whole screensRect.
        var before = root.acceptedSignals
        SelectionEditor.keyPress(0x01000004, false, false) // Return
        SelectionEditor.keyRelease(0x01000004)
        check("return_accepts_empty_as_screens", root.acceptedSignals === before + 1
            && root.acceptedRect.width === 1000 && root.acceptedRect.height === 800,
            JSON.stringify(root.acceptedRect))

        // Invokable acceptSelection carries actions.
        SelectionEditor.setSelectionRect(50, 60, 70, 80)
        var ok = SelectionEditor.acceptSelection(3)
        check("accept_selection_invokable", ok === true && root.acceptedSignals === before + 2
            && root.acceptedRect.x === 50 && root.acceptedRect.width === 70
            && root.acceptedActions === 3,
            ok + " " + JSON.stringify(root.acceptedRect) + " actions=" + root.acceptedActions)

        // Hover cursor shape.
        SelectionEditor.hoverMove(85, 100)
        check("hover_inside_cursor", SelectionEditor.cursorShape() === 17, SelectionEditor.cursorShape())
        SelectionEditor.hoverMove(10, 10)
        check("hover_outside_cursor", SelectionEditor.cursorShape() === 2, SelectionEditor.cursorShape())

        // Remember selection Always: accept stores aligned rect, reset restores it.
        Settings.rememberSelectionRect = Settings.Always
        SelectionEditor.setSelectionRect(10.4, 20.6, 30.2, 40.1)
        SelectionEditor.acceptSelection(0)
        SelectionEditor.setSelectionRect(0, 0, 0, 0)
        SelectionEditor.reset()
        check("remember_always_reset",
            SelectionEditor.selection.x === 10 && SelectionEditor.selection.y === 20
            && SelectionEditor.selection.width === 31 && SelectionEditor.selection.height === 41,
            SelectionEditor.selection.x + "," + SelectionEditor.selection.y + " "
            + SelectionEditor.selection.width + "x" + SelectionEditor.selection.height)
        Settings.rememberSelectionRect = Settings.UntilClosed
        SelectionEditor.reset()
        check("remember_until_closed_keeps",
            SelectionEditor.selection.x === 10 && SelectionEditor.selection.width === 31,
            SelectionEditor.selection.x + " " + SelectionEditor.selection.width)

        console.log("SELECTION_TEST_RESULT pass=" + root.pass + " fail=" + root.fail)
        Qt.quit()
    }
}
