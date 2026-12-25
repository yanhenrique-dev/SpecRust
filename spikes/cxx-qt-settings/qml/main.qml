import QtQuick
import QtQuick.Controls as QQC
import org.kde.kirigami as Kirigami
import org.kde.spectacle.settingsspike 1.0

QQC.ApplicationWindow {
    id: root
    visible: true
    width: 640
    height: 420
    title: "Settings QML bridge (spike F1)"
    color: palette.window

    QmlSettings {
        id: settings
    }

    Column {
        anchors.centerIn: parent
        spacing: 10
        Kirigami.Heading {
            level: 2
            text: "Settings Rust + QLocale no QML"
        }
        QQC.Label {
            text: "autoSaveImage (inicial): " + settings.autoSaveImage
        }
        QQC.Label {
            text: "Template: " + settings.imageFilenameTemplate
        }
        QQC.Label {
            text: "Preview (QLocale): " + settings.filenamePreview
        }
    }

    Component.onCompleted: {
        // Valores iniciais vindos do spectacle-config (fixture do spike).
        console.log("SPIKE_SETTINGS_INITIAL autoSave=" + settings.autoSaveImage + " template=" + settings.imageFilenameTemplate)
        settings.setTemplate("Foto_<dddd>_<dd>_<MMMM>_<yyyy>_<HH><mm><ss>_<title>")
        settings.setAutoSave(true)
        settings.updateIncludePointer(true)
        console.log("SPIKE_SETTINGS_AFTER preview=" + settings.filenamePreview)
        var ok = settings.saveNow()
        console.log("SPIKE_SETTINGS_SAVED ok=" + ok + " path=" + settings.savedPath)
    }

    Timer {
        interval: 700
        running: true
        onTriggered: {
            settings.reportReady(settings.filenamePreview, settings.autoSaveImage, settings.savedPath)
            Qt.quit()
        }
    }
}
