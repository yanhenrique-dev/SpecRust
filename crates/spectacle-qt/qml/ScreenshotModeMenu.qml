pragma Singleton
import QtQuick

// Stub F3 do menu C++ (será substituído pelo modelo/shim de menus).
QtObject {
    property bool visible: false
    function popup(item) {
        console.log("MENU_STUB_POPUP ScreenshotModeMenu")
    }
}
