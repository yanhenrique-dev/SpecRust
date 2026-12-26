// SPDX-FileCopyrightText: 2025 Jhair Paris <dev@jhairparis.com>
// SPDX-FileCopyrightText: 2019 David Redondo <kde@david-redondo.de>
// SPDX-FileCopyrightText: 2015 Boudhayan Gupta <bgupta@kde.org>
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Preferências → General → Text Recognition (OCR) (F6.3). Porta a seção OCR
// de GeneralOptions.ui/GeneralOptionsPage.cpp + OcrLanguageSelector.cpp.
Item {
    id: root
    objectName: "ocrPreferencesDialog"
    implicitWidth: 560
    implicitHeight: 430
    property bool finished: false
    signal closeRequested()

    Component.onCompleted: {
        OcrPreferences.beginEdit()
    }
    Component.onDestruction: {
        if (!root.finished) {
            OcrPreferences.cancelEdit()
        }
    }

    Connections {
        target: SpectacleCore
        function onOcrStatusChanged() { OcrPreferences.syncStatus() }
        function onOcrAvailableChanged() { OcrPreferences.syncStatus() }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.mediumSpacing

        QQC.Label {
            objectName: "ocrSectionTitle"
            text: i18n("Text Recognition (OCR)")
            font.bold: true
            font.pointSize: Math.round(QmlUtils.fontMetrics.font.pointSize * 1.25)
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
            Layout.preferredHeight: 130
            clip: true
            visible: { OcrPreferences.revision; return OcrPreferences.available() }
            enabled: { OcrPreferences.revision; return !OcrPreferences.processing() }

            Column {
                width: languageScroll.availableWidth
                spacing: 0

                Repeater {
                    objectName: "ocrLanguageRepeater"
                    model: {
                        OcrPreferences.revision
                        return OcrPreferences.languageCodes()
                    }
                    delegate: QQC.CheckBox {
                        objectName: "ocrLanguage_" + modelData
                        width: parent.width
                        text: {
                            OcrPreferences.revision
                            return OcrPreferences.languageName(modelData)
                        }
                        checked: {
                            OcrPreferences.revision
                            return OcrPreferences.isLanguageChecked(modelData)
                        }
                        enabled: {
                            OcrPreferences.revision
                            return OcrPreferences.isLanguageEnabled(modelData)
                        }
                        onToggled: {
                            OcrPreferences.setLanguageChecked(modelData, checked)
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            visible: { OcrPreferences.revision; return OcrPreferences.available() }
            spacing: Kirigami.Units.smallSpacing

            QQC.Label {
                objectName: "closeAfterOcrLabel"
                text: i18n("Text extraction:")
            }
            QQC.CheckBox {
                objectName: "closeAfterOcrCheck"
                text: i18n("Close after extraction (skips auto-save)")
                checked: {
                    OcrPreferences.revision
                    return OcrPreferences.closeAfterOcr
                }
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
            spacing: Kirigami.Units.smallSpacing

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

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Kirigami.Units.mediumSpacing

            QQC.Button {
                objectName: "ocrDefaultsButton"
                text: i18n("Defaults")
                enabled: {
                    OcrPreferences.revision
                    return OcrPreferences.available() && !OcrPreferences.processing()
                }
                onClicked: OcrPreferences.applyDefaults()
            }
            QQC.Button {
                objectName: "ocrCancelButton"
                text: i18n("Cancel")
                onClicked: {
                    OcrPreferences.cancelEdit()
                    root.finished = true
                    root.closeRequested()
                }
            }
            QQC.Button {
                objectName: "ocrApplyButton"
                text: i18n("Apply")
                enabled: {
                    OcrPreferences.revision
                    return OcrPreferences.hasChanges() && !OcrPreferences.processing()
                }
                onClicked: OcrPreferences.apply()
            }
            QQC.Button {
                objectName: "ocrOkButton"
                text: i18n("OK")
                enabled: {
                    OcrPreferences.revision
                    return !OcrPreferences.processing()
                }
                onClicked: {
                    OcrPreferences.apply()
                    root.finished = true
                    root.closeRequested()
                }
            }
        }
    }
}
