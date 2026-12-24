import QtQuick
import QtQuick.Controls

Rectangle {
    width: 360
    height: 220
    color: "#202124"

    Button {
        id: openButton
        anchors.centerIn: parent
        text: "Abrir menu (QMenu C++)"
        onClicked: menuHost.popup(openButton)
    }

    Timer {
        interval: 150
        running: true
        onTriggered: {
            console.log("QML_MENU_SPIKE click");
            menuHost.popup(openButton)
        }
    }
}
