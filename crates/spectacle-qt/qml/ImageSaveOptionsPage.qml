// SPDX-FileCopyrightText: 2026 Spectacle Rust migration
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Dialogs as QQD
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Preferences → Image Saving (port of ImageSaveOptions.ui/Page.cpp).
Item {
    id: root
    objectName: "imageSaveOptionsPage"

    QQD.FolderDialog {
        id: imageFolderDialog
        title: i18n("Select Save Location")
        onAccepted: {
            let url = selectedFolder.toString()
            if (!url.endsWith("/"))
                url += "/"
            Settings.imageSaveLocation = url
        }
    }

    function formatKeys() { return ["png", "jpeg", "webp", "avif", "jxl"] }
    function formatTitle(key) {
        return ({ png: "PNG", jpeg: "JPEG", webp: "WebP", avif: "AVIF", jxl: "JXL" })[key] || key
    }
    function formatDescription(key) {
        return ({
            png: "Lossless, high compatibility",
            jpeg: "Lossy, high compatibility",
            webp: "Lossy or lossless, fair compatibility",
            avif: "Lossy or lossless, low compatibility",
            jxl: "Lossy or lossless, low compatibility"
        })[key] || ""
    }
    function currentFormatIndex() {
        return Math.max(0, formatKeys().indexOf(Settings.preferredImageFormat.toLowerCase()))
    }
    function setFormatByIndex(index) {
        let keys = formatKeys()
        if (index >= 0 && index < keys.length) {
            Settings.preferredImageFormat = keys[index]
        }
    }
    function qc() { return Settings.imageCompressionQuality }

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
                    id: imageSaveLocationField
                    objectName: "imageSaveLocationField"
                    Layout.fillWidth: true
                    text: Settings.imageSaveLocation
                    onEditingFinished: Settings.imageSaveLocation = text
                    TextContextMenuConnection {
                        target: imageSaveLocationField
                    }
                }
                QQC.Button {
                    objectName: "imageBrowseButton"
                    text: i18n("Browse…")
                    onClicked: imageFolderDialog.open()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                QQC.Label {
                    text: i18n("Compression Quality:")
                    Layout.preferredWidth: 190
                    enabled: Settings.imageFormatSupportsQuality(Settings.preferredImageFormat)
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    QQC.Slider {
                        objectName: "imageQualitySlider"
                        Layout.fillWidth: true
                        from: 0
                        to: 100
                        stepSize: 1
                        value: { Settings.preferredImageFormat; return Settings.imageCompressionQuality }
                        enabled: Settings.imageFormatSupportsQuality(Settings.preferredImageFormat)
                        onMoved: Settings.imageCompressionQuality = Math.round(value)
                    }
                    QQC.Label {
                        text: i18n("For lossy image formats like JPEG")
                        font.pointSize: Math.max(1, Math.round(QmlUtils.fontMetrics.font.pointSize * 0.8))
                        enabled: Settings.imageFormatSupportsQuality(Settings.preferredImageFormat)
                    }
                }
                QQC.SpinBox {
                    objectName: "imageQualitySpin"
                    from: 0
                    to: 100
                    editable: true
                    textFromValue: function(value) { return value + "%" }
                    valueFromText: function(text) { return parseInt(text) || 0 }
                    value: { Settings.preferredImageFormat; return Settings.imageCompressionQuality }
                    enabled: Settings.imageFormatSupportsQuality(Settings.preferredImageFormat)
                    onValueModified: Settings.imageCompressionQuality = value
                }
            }

            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Filename:"); Layout.preferredWidth: 190 }
                QQC.TextField {
                    id: imageTemplateField
                    objectName: "imageFilenameTemplateField"
                    Layout.fillWidth: true
                    placeholderText: "%d"
                    text: Settings.imageFilenameTemplate
                    onTextEdited: Settings.imageFilenameTemplate = text
                    TextContextMenuConnection {
                        target: imageTemplateField
                    }
                }
                QQC.ComboBox {
                    objectName: "imageFormatCombo"
                    Layout.preferredWidth: 150
                    model: root.formatKeys()
                    currentIndex: { Settings.preferredImageFormat; return root.currentFormatIndex() }
                    enabled: Settings.imageFormatSupported(root.formatKeys()[root.currentFormatIndex()])
                    onActivated: function(index) { root.setFormatByIndex(index) }
                    delegate: QQC.ItemDelegate {
                        required property string modelData
                        required property int index
                        width: ListView.view ? ListView.view.width : 200
                        enabled: Settings.imageFormatSupported(modelData)
                        contentItem: QQC.Label {
                            text: root.formatTitle(modelData) + " — " + root.formatDescription(modelData)
                            elide: Text.ElideRight
                        }
                    }
                    contentItem: QQC.Label {
                        text: root.formatTitle(root.formatKeys()[root.currentFormatIndex()])
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Preview:"); Layout.preferredWidth: 190 }
                QQC.Label {
                    objectName: "imagePreviewLabel"
                    Layout.fillWidth: true
                    text: "<filename>" + Settings.imageSavePreview + "</filename>"
                    textFormat: Text.RichText
                    elide: Text.ElideMiddle
                }
            }

            PlaceholderTable {
                objectName: "imagePlaceholderTable"
                Layout.fillWidth: true
                targetField: imageTemplateField
            }
            Item { Layout.preferredHeight: 4 }
        }
    }
}
