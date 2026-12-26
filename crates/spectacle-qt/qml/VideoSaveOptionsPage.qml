// SPDX-FileCopyrightText: 2026 Spectacle Rust migration
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Dialogs as QQD
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Preferences → Video Saving (port of VideoSaveOptions.ui/Page.cpp).
Item {
    id: root
    objectName: "videoSaveOptionsPage"

    QQD.FolderDialog {
        id: videoFolderDialog
        title: i18n("Select Save Location")
        onAccepted: {
            let url = selectedFolder.toString()
            if (!url.endsWith("/"))
                url += "/"
            Settings.videoSaveLocation = url
        }
    }

    function formatExtension(format) { return Settings.videoFormatExtension(format) }

    QQC.ScrollView {
        anchors.fill: parent
        clip: true
        contentWidth: availableWidth
        ColumnLayout {
            width: root.width
            spacing: Kirigami.Units.mediumSpacing

            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Save Location:"); Layout.preferredWidth: 190 }
                QQC.TextField {
                    id: videoSaveLocationField
                    objectName: "videoSaveLocationField"
                    Layout.fillWidth: true
                    text: Settings.videoSaveLocation
                    onEditingFinished: Settings.videoSaveLocation = text
                    TextContextMenuConnection {
                        target: videoSaveLocationField
                    }
                }
                QQC.Button {
                    objectName: "videoBrowseButton"
                    text: i18n("Browse…")
                    onClicked: videoFolderDialog.open()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Filename:"); Layout.preferredWidth: 190 }
                QQC.TextField {
                    id: videoTemplateField
                    objectName: "videoFilenameTemplateField"
                    Layout.fillWidth: true
                    text: Settings.videoFilenameTemplate
                    onTextEdited: Settings.videoFilenameTemplate = text
                    TextContextMenuConnection {
                        target: videoTemplateField
                    }
                }
                QQC.ComboBox {
                    objectName: "videoFormatCombo"
                    Layout.preferredWidth: 230
                    model: VideoFormatModel.count
                    currentIndex: {
                        Settings.preferredVideoFormat
                        return Math.max(0, VideoFormatModel.indexOfFormat(Settings.preferredVideoFormat))
                    }
                    displayText: VideoFormatModel.displayAt(currentIndex)
                    onActivated: function(index) {
                        Settings.preferredVideoFormat = VideoFormatModel.formatAt(index)
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Preview:"); Layout.preferredWidth: 190 }
                QQC.Label {
                    objectName: "videoPreviewLabel"
                    Layout.fillWidth: true
                    text: "<filename>" + Settings.videoSavePreview + "</filename>"
                    textFormat: Text.RichText
                    elide: Text.ElideMiddle
                }
            }

            PlaceholderTable {
                objectName: "videoPlaceholderTable"
                Layout.fillWidth: true
                targetField: videoTemplateField
            }
            Item { Layout.preferredHeight: 4 }
        }
    }
}
