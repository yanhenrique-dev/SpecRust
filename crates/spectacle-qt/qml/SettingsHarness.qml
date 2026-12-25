import QtQuick
import QtQuick.Controls as QQC
import org.kde.spectacle.private 1.0

QQC.ApplicationWindow {
    id: root
    visible: false
    width: 320
    height: 200

    Component.onCompleted: {
        console.log("SETTINGS_TEST_INITIAL autoSave=" + Settings.autoSaveImage
            + " template=" + Settings.imageFilenameTemplate
            + " preview=" + Settings.filenamePreview
            + " includePointer=" + Settings.includePointer)
        console.log("SETTINGS_TEST_ENUMS magnifier=" + Settings.showMagnifier
            + " never=" + Settings.ShowMagnifierNever
            + " always=" + Settings.ShowMagnifierAlways
            + " shiftHeld=" + Settings.ShowMagnifierShiftHeld
            + " remember=" + Settings.rememberSelectionRect
            + " neverR=" + Settings.Never
            + " alwaysR=" + Settings.Always
            + " untilClosedR=" + Settings.UntilClosed)

        Settings.autoSaveImage = true
        Settings.includePointer = true
        Settings.useReleaseToCapture = true
        Settings.showMagnifier = Settings.ShowMagnifierAlways
        Settings.rememberSelectionRect = Settings.Always
        Settings.captureDelay = 1.5
        Settings.captureMode = 4
        Settings.captureOnClick = true
        Settings.videoRecordSystemAudio = true
        Settings.selectionRect = Qt.rect(10, 20, 300, 200)
        Settings.imageFilenameTemplate = "Foto_<dddd>_<dd>_<MMMM>_<yyyy>_<HH><mm><ss>_<title>"

        console.log("SETTINGS_TEST_CHANGED autoSave=" + Settings.autoSaveImage
            + " includePointer=" + Settings.includePointer
            + " release=" + Settings.useReleaseToCapture
            + " magnifier=" + Settings.showMagnifier
            + " remember=" + Settings.rememberSelectionRect
            + " delay=" + Settings.captureDelay
            + " mode=" + Settings.captureMode
            + " onClick=" + Settings.captureOnClick
            + " sysAudio=" + Settings.videoRecordSystemAudio
            + " rect=" + Settings.selectionRect.x + "," + Settings.selectionRect.y + ","
            + Settings.selectionRect.width + "," + Settings.selectionRect.height
            + " template=" + Settings.imageFilenameTemplate)

        var golden = Settings.previewForAt("Foto_<dddd>_<dd>_<MMMM>_<yyyy>_<HH><mm><ss>_<title>", 1553287405123)
        console.log("SETTINGS_TEST_GOLDEN preview=" + golden)
        console.log("SETTINGS_TEST_SAVED ok=" + Settings.saveNow())
        Qt.quit()
    }
}
