// SPDX-FileCopyrightText: 2026 Spectacle Rust migration
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Preferences → Shortcuts (port of ShortcutsOptionsPage.cpp; 10 ações).
Item {
    id: root
    objectName: "shortcutsOptionsPage"

    QQC.ScrollView {
        anchors.fill: parent
        clip: true
        contentWidth: availableWidth
        ColumnLayout {
            width: root.width
            spacing: Kirigami.Units.smallSpacing

            Repeater {
                model: ShortcutsEditor.actionCount()
                delegate: RowLayout {
                    required property int index
                    Layout.fillWidth: true
                    QQC.Label {
                        text: { ShortcutsEditor.revision; return ShortcutsEditor.actionLabel(index) }
                        Layout.preferredWidth: 220
                        wrapMode: Text.WordWrap
                    }
                    QQC.TextField {
                        id: shortcutField
                        objectName: "shortcutField_" + index
                        Layout.fillWidth: true
                        text: { ShortcutsEditor.revision; return ShortcutsEditor.keysText(index) }
                        onEditingFinished: {
                            ShortcutsEditor.setKeysText(index, text)
                        }
                        TextContextMenuConnection {
                            target: shortcutField
                        }
                    }
                }
            }
            Item { Layout.preferredHeight: 4 }
        }
    }
}
