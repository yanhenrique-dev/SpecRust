// SPDX-FileCopyrightText: 2026 Spectacle Rust migration
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Preferences → General (port of GeneralOptions.ui/GeneralOptionsPage.cpp).
Item {
    id: root
    objectName: "generalOptionsPage"

    QQC.ScrollView {
        anchors.fill: parent
        clip: true
        contentWidth: availableWidth

        ColumnLayout {
            width: root.width
            spacing: Kirigami.Units.mediumSpacing

            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("When launching Spectacle:"); Layout.preferredWidth: 210 }
                QQC.ComboBox {
                    objectName: "launchActionCombo"
                    Layout.fillWidth: true
                    model: [
                        "Take rectangular screenshot",
                        "Take full screen screenshot",
                        "Use last-used capture mode",
                        "Do not take a screenshot automatically"
                    ]
                    currentIndex: Settings.launchAction
                    onActivated: Settings.launchAction = currentIndex
                }
            }

            QQC.Label { text: i18n("After taking a screenshot:"); font.bold: true }
            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: ""; Layout.preferredWidth: 210 }
                QQC.CheckBox {
                    objectName: "autoSaveImageCheck"
                    text: i18n("Save file to default folder")
                    checked: Settings.autoSaveImage
                    onToggled: Settings.autoSaveImage = checked
                }
            }
            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: ""; Layout.preferredWidth: 210 }
                QQC.ComboBox {
                    objectName: "clipboardGroupCombo"
                    Layout.fillWidth: true
                    model: [
                        "Do not copy anything",
                        "Copy image to clipboard",
                        "Copy file location to clipboard"
                    ]
                    currentIndex: Settings.clipboardGroup
                    onActivated: Settings.clipboardGroup = currentIndex
                }
            }

            Kirigami.Heading {
                objectName: "runningTitle"
                level: 2
                text: i18n("While Spectacle is running")
            }
            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Press screenshot key to:"); Layout.preferredWidth: 210 }
                QQC.ComboBox {
                    objectName: "printKeyCombo"
                    Layout.fillWidth: true
                    model: Settings.isWaylandSession()
                        ? ["Take a new Screenshot", "Open a new Spectacle window"]
                        : ["Take a new Screenshot", "Open a new Spectacle window", "Return focus to Spectacle"]
                    currentIndex: Math.min(Settings.printKeyRunningAction, count - 1)
                    onActivated: Settings.printKeyRunningAction = currentIndex
                }
            }

            Kirigami.Heading {
                objectName: "regionTitle"
                level: 2
                text: i18n("Rectangular Region Selection")
            }
            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("General:"); Layout.preferredWidth: 210 }
                ColumnLayout {
                    QQC.CheckBox {
                        objectName: "useLightMaskColorCheck"
                        text: i18n("Use light background")
                        checked: Settings.useLightMaskColor
                        onToggled: Settings.useLightMaskColor = checked
                    }
                    QQC.CheckBox {
                        objectName: "useReleaseToCaptureCheck"
                        text: i18n("Accept on click-and-release")
                        checked: Settings.useReleaseToCapture
                        onToggled: Settings.useReleaseToCapture = checked
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Show magnifier:"); Layout.preferredWidth: 210 }
                QQC.ComboBox {
                    objectName: "showMagnifierCombo"
                    Layout.fillWidth: true
                    model: ["Never", "Always", "While holding Shift"]
                    currentIndex: Settings.showMagnifier
                    onActivated: Settings.showMagnifier = currentIndex
                }
            }
            RowLayout {
                Layout.fillWidth: true
                QQC.Label { text: i18n("Remember selected area:"); Layout.preferredWidth: 210 }
                QQC.ComboBox {
                    objectName: "rememberSelectionRectCombo"
                    Layout.fillWidth: true
                    model: ["Never", "Always", "Until Spectacle is closed"]
                    currentIndex: Settings.rememberSelectionRect
                    onActivated: Settings.rememberSelectionRect = currentIndex
                }
            }

            Kirigami.Heading {
                objectName: "ocrSectionTitle"
                level: 2
                text: i18n("Text Recognition (OCR)")
            }
            QQC.Label {
                objectName: "ocrLanguageLabel"
                text: i18n("Languages for OCR:")
                visible: { OcrPreferences.revision; return OcrPreferences.available() }
                enabled: { OcrPreferences.revision; return !OcrPreferences.processing() }
            }
            QQC.ScrollView {
                id: languageScroll
                objectName: "ocrLanguageScroll"
                Layout.fillWidth: true
                Layout.preferredHeight: 110
                clip: true
                visible: { OcrPreferences.revision; return OcrPreferences.available() }
                enabled: { OcrPreferences.revision; return !OcrPreferences.processing() }
                Column {
                    width: languageScroll.availableWidth
                    spacing: 0
                    Repeater {
                        objectName: "ocrLanguageRepeater"
                        model: { OcrPreferences.revision; return OcrPreferences.languageCodes() }
                        delegate: QQC.CheckBox {
                            objectName: "ocrLanguage_" + modelData
                            width: parent.width
                            text: { OcrPreferences.revision; return OcrPreferences.languageName(modelData) }
                            checked: { OcrPreferences.revision; return OcrPreferences.isLanguageChecked(modelData) }
                            enabled: { OcrPreferences.revision; return OcrPreferences.isLanguageEnabled(modelData) }
                            onToggled: OcrPreferences.setLanguageChecked(modelData, checked)
                        }
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                visible: { OcrPreferences.revision; return OcrPreferences.available() }
                QQC.Label {
                    objectName: "closeAfterOcrLabel"
                    text: i18n("Text extraction:")
                }
                QQC.CheckBox {
                    objectName: "closeAfterOcrCheck"
                    text: i18n("Close after extraction (skips auto-save)")
                    checked: { OcrPreferences.revision; return OcrPreferences.closeAfterOcr }
                    onToggled: OcrPreferences.writeCloseAfterOcr(checked)
                }
                QQC.Label {
                    objectName: "closeAfterOcrHelp"
                    text: "?"
                    property string helpToolTip: i18n("Spectacle will close after text extraction and automatic saving will be skipped.")
                    QQC.ToolTip.text: helpToolTip
                    QQC.ToolTip.visible: helpHover.hovered
                    HoverHandler { id: helpHover }
                }
                Item { Layout.fillWidth: true }
            }
            RowLayout {
                objectName: "ocrUnavailableRow"
                Layout.fillWidth: true
                visible: { OcrPreferences.revision; return !OcrPreferences.available() }
                QQC.Label {
                    objectName: "ocrUnavailableLabel"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: i18n("OCR functionality is not available")
                }
                QQC.Label {
                    objectName: "ocrUnavailableHelp"
                    text: "?"
                    property string helpToolTip: i18n("Please install the required packages:\n• tesseract\n• tesseract language data (e.g., tesseract-ocr-eng for English)")
                    QQC.ToolTip.text: helpToolTip
                    QQC.ToolTip.visible: unavailableHover.hovered
                    HoverHandler { id: unavailableHover }
                }
            }
            Item { Layout.preferredHeight: 4 }
        }
    }
}
