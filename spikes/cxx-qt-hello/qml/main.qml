import QtQuick
import QtQuick.Controls as QQC
import org.kde.kirigami as Kirigami
import org.kde.spectacle.spike 1.0

QQC.ApplicationWindow {
    id: root
    visible: true
    width: 520
    height: 360
    title: "CXX-Qt 0.10 + Kirigami (spike F0)"
    color: palette.window
    readonly property string qmlEngine: "QtQuick"

    Bridge {
        id: bridge
        counter: 1
        message: "Bridge Rust pronta"
    }

    Column {
        anchors.centerIn: parent
        spacing: 12
        Kirigami.Heading {
            level: 2
            text: "CXX-Qt + Kirigami + Rust"
        }
        QQC.Label {
            text: "Mensagem: " + bridge.message
        }
        QQC.Button {
            text: "Incrementar (Rust)"
            onClicked: bridge.increment()
        }
        QQC.Label {
            text: "Contador: " + bridge.counter
        }
    }

    Component.onCompleted: {
        bridge.increment()
        console.log("SPIKE_QML_LOADED engine=" + root.qmlEngine + " counter=" + bridge.counter)
    }

    Timer {
        interval: 900
        running: true
        onTriggered: {
            bridge.reportReady(bridge.counter)
            Qt.quit()
        }
    }
}
