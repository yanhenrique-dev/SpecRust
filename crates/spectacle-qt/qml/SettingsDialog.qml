// SPDX-FileCopyrightText: 2026 Spectacle Rust migration
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Preferences dialog (port of SettingsDialog.cpp): 4 list pages + OK/Cancel/
// Apply/Reset/Help. O nome de objeto raiz `ocrPreferencesDialog` é mantido
// para compatibilidade com o probe OCR da F6.3.
Item {
    id: root
    objectName: "ocrPreferencesDialog"
    implicitWidth: 800
    implicitHeight: 620
    signal closeRequested()
    property bool finished: false
    property string currentPage: "general"
    readonly property int currentPageIndex: Math.max(0, root.pageKeys.indexOf(root.currentPage))
    property int settingsRevision: 0
    property var snapshot: ({})
    property int snapshotRevision: 0
    property int ocrRevision: 0
    property int shortcutsRevision: 0

    readonly property var pageNames: ["General", "Image Saving", "Video Saving", "Shortcuts"]
    readonly property var pageIcons: ["spectacle", "image-x-generic", "video-x-generic", "preferences-desktop-keyboard"]
    readonly property var pageKeys: ["general", "image", "video", "shortcuts"]

    function currentSnapshot() {
        return {
            launchAction: Settings.launchAction,
            printKeyRunningAction: Settings.printKeyRunningAction,
            autoSaveImage: Settings.autoSaveImage,
            clipboardGroup: Settings.clipboardGroup,
            useLightMaskColor: Settings.useLightMaskColor,
            useReleaseToCapture: Settings.useReleaseToCapture,
            showMagnifier: Settings.showMagnifier,
            rememberSelectionRect: Settings.rememberSelectionRect,
            imageSaveLocation: Settings.imageSaveLocation,
            imageCompressionQuality: Settings.imageCompressionQuality,
            preferredImageFormat: Settings.preferredImageFormat,
            imageFilenameTemplate: Settings.imageFilenameTemplate,
            videoSaveLocation: Settings.videoSaveLocation,
            preferredVideoFormat: Settings.preferredVideoFormat,
            videoFilenameTemplate: Settings.videoFilenameTemplate
        }
    }

    function restoreSnapshot(s) {
        Settings.launchAction = s.launchAction
        Settings.printKeyRunningAction = s.printKeyRunningAction
        Settings.autoSaveImage = s.autoSaveImage
        Settings.clipboardGroup = s.clipboardGroup
        Settings.useLightMaskColor = s.useLightMaskColor
        Settings.useReleaseToCapture = s.useReleaseToCapture
        Settings.showMagnifier = s.showMagnifier
        Settings.rememberSelectionRect = s.rememberSelectionRect
        Settings.imageSaveLocation = s.imageSaveLocation
        Settings.imageCompressionQuality = s.imageCompressionQuality
        Settings.preferredImageFormat = s.preferredImageFormat
        Settings.imageFilenameTemplate = s.imageFilenameTemplate
        Settings.videoSaveLocation = s.videoSaveLocation
        Settings.preferredVideoFormat = s.preferredVideoFormat
        Settings.videoFilenameTemplate = s.videoFilenameTemplate
    }

    function pageModified() {
        if (root.currentPage === "shortcuts")
            return ShortcutsEditor.hasChanges()
        let snap = root.snapshot
        switch (root.currentPage) {
        case "general":
            return Settings.launchAction !== snap.launchAction
                || Settings.printKeyRunningAction !== snap.printKeyRunningAction
                || Settings.autoSaveImage !== snap.autoSaveImage
                || Settings.clipboardGroup !== snap.clipboardGroup
                || Settings.useLightMaskColor !== snap.useLightMaskColor
                || Settings.useReleaseToCapture !== snap.useReleaseToCapture
                || Settings.showMagnifier !== snap.showMagnifier
                || Settings.rememberSelectionRect !== snap.rememberSelectionRect
                || (OcrPreferences.available() && OcrPreferences.hasChanges())
        case "image":
            return Settings.imageSaveLocation !== snap.imageSaveLocation
                || Settings.imageCompressionQuality !== snap.imageCompressionQuality
                || Settings.preferredImageFormat !== snap.preferredImageFormat
                || Settings.imageFilenameTemplate !== snap.imageFilenameTemplate
        case "video":
            return Settings.videoSaveLocation !== snap.videoSaveLocation
                || Settings.preferredVideoFormat !== snap.preferredVideoFormat
                || Settings.videoFilenameTemplate !== snap.videoFilenameTemplate
        }
        return false
    }

    function anyModified() {
        root.settingsRevision
        root.ocrRevision
        root.shortcutsRevision
        ShortcutsEditor.revision
        OcrPreferences.revision
        return root.pageModified()
            || (OcrPreferences.available() && OcrPreferences.hasChanges())
    }

    function apply() {
        Settings.saveNow()
        ShortcutsEditor.applyChanges()
        OcrPreferences.apply()
        root.snapshot = root.currentSnapshot()
        root.settingsRevision += 1
        root.shortcutsRevision += 1
        root.ocrRevision += 1
    }

    function cancel() {
        root.restoreSnapshot(root.snapshot)
        ShortcutsEditor.resetChanges()
        OcrPreferences.cancelEdit()
        root.finished = true
        root.closeRequested()
    }

    function defaults() {
        switch (root.currentPage) {
        case "general":
            Settings.launchAction = 0
            Settings.printKeyRunningAction = 0
            Settings.autoSaveImage = false
            Settings.clipboardGroup = 0
            Settings.useLightMaskColor = false
            Settings.useReleaseToCapture = false
            Settings.showMagnifier = 2
            Settings.rememberSelectionRect = 2
            OcrPreferences.applyDefaults()
            break
        case "image":
            Settings.imageSaveLocation = Settings.defaultImageSaveLocation()
            Settings.imageCompressionQuality = 90
            Settings.preferredImageFormat = "png"
            Settings.imageFilenameTemplate = "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>"
            break
        case "video":
            Settings.videoSaveLocation = Settings.defaultVideoSaveLocation()
            Settings.preferredVideoFormat = 1
            Settings.videoFilenameTemplate = "Screencast_<yyyy><MM><dd>_<HH><mm><ss>"
            break
        case "shortcuts":
            ShortcutsEditor.restoreDefaults()
            break
        }
        root.settingsRevision += 1
    }

    Component.onCompleted: {
        root.snapshot = root.currentSnapshot()
        root.settingsRevision += 1
        root.shortcutsRevision += 1
        OcrPreferences.beginEdit()
    }
    Component.onDestruction: {
        if (!root.finished)
            root.cancel()
    }

    Connections {
        target: Settings
        function onLaunchActionChanged() { root.settingsRevision += 1 }
        function onPrintKeyRunningActionChanged() { root.settingsRevision += 1 }
        function onAutoSaveImageChanged() { root.settingsRevision += 1 }
        function onClipboardGroupChanged() { root.settingsRevision += 1 }
        function onUseLightMaskColorChanged() { root.settingsRevision += 1 }
        function onUseReleaseToCaptureChanged() { root.settingsRevision += 1 }
        function onShowMagnifierChanged() { root.settingsRevision += 1 }
        function onRememberSelectionRectChanged() { root.settingsRevision += 1 }
        function onImageSaveLocationChanged() { root.settingsRevision += 1 }
        function onImageCompressionQualityChanged() { root.settingsRevision += 1 }
        function onPreferredImageFormatChanged() { root.settingsRevision += 1 }
        function onImageFilenameTemplateChanged() { root.settingsRevision += 1 }
        function onVideoSaveLocationChanged() { root.settingsRevision += 1 }
        function onPreferredVideoFormatChanged() { root.settingsRevision += 1 }
        function onVideoFilenameTemplateChanged() { root.settingsRevision += 1 }
    }
    Connections {
        target: OcrPreferences
        function onRevisionChanged() { root.ocrRevision += 1 }
    }
    Connections {
        target: ShortcutsEditor
        function onRevisionChanged() { root.shortcutsRevision += 1 }
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        ListView {
            objectName: "settingsPageList"
            Layout.preferredWidth: 190
            Layout.fillHeight: true
            clip: true
            model: root.pageNames
            currentIndex: root.pageKeys.indexOf(root.currentPage)
            delegate: QQC.ItemDelegate {
                required property string modelData
                required property int index
                width: ListView.view.width
                text: modelData
                icon.name: root.pageIcons[index]
                highlighted: index === root.currentPageIndex
                onClicked: root.currentPage = root.pageKeys[index]
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Kirigami.Units.mediumSpacing

            QQC.Label {
                objectName: "settingsPageTitle"
                text: root.pageNames[Math.max(0, root.pageKeys.indexOf(root.currentPage))]
                font.bold: true
                font.pointSize: Math.round(QmlUtils.fontMetrics.font.pointSize * 1.35)
            }

            StackLayout {
                objectName: "settingsPageStack"
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: Math.max(0, root.pageKeys.indexOf(root.currentPage))
                GeneralOptionsPage {}
                ImageSaveOptionsPage {}
                VideoSaveOptionsPage {}
                ShortcutsOptionsPage {}
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.mediumSpacing
                QQC.Button {
                    objectName: "settingsHelpButton"
                    text: i18n("Help")
                }
                Item { Layout.fillWidth: true }
                QQC.Button {
                    objectName: "ocrDefaultsButton"
                    text: i18n("Defaults")
                    onClicked: root.defaults()
                }
                QQC.Button {
                    objectName: "ocrCancelButton"
                    text: i18n("Cancel")
                    onClicked: root.cancel()
                }
                QQC.Button {
                    objectName: "ocrApplyButton"
                    text: i18n("Apply")
                    enabled: root.anyModified() && !OcrPreferences.processing()
                    onClicked: root.apply()
                }
                QQC.Button {
                    objectName: "ocrOkButton"
                    text: i18n("OK")
                    enabled: !OcrPreferences.processing()
                    onClicked: {
                        root.apply()
                        root.finished = true
                        root.closeRequested()
                    }
                }
            }
        }
    }
}
