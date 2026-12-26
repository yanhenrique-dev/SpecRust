// SPDX-FileCopyrightText: 2026 Spectacle Rust migration
// SPDX-License-Identifier: LGPL-2.0-or-later

import QtQuick
import QtQuick.Controls as QQC
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.spectacle.private

// Tabela clicável de placeholders de filename (SaveOptionsUtils.h).
ColumnLayout {
    id: root
    property Item targetField
    property var extraModel: []
    property var baseModel: []
    spacing: 2

    function activateLink(link) {
        if (link === "showmore") {
            root.showExtras = true
        } else if (link === "showfewer") {
            root.showExtras = false
        } else if (targetField) {
            let token = link === "/" ? "/" : ("<" + link + ">")
            targetField.insert(targetField.cursorPosition, token)
        }
    }

    property bool showExtras: false
    property string tableHtml: {
        root.showExtras
        let rows = Settings.filenamePlaceholders(root.showExtras)
        let html = "<p>" + i18n("You can use the following placeholders in the filename, which will be replaced with actual text when the file is saved:") + "</p><table cellspacing='0' cellpadding='2'>"
        for (let i = 0; i < rows.length; ++i) {
            let parts = rows[i].split("\t")
            let token = parts[0]
            let description = parts[1] || ""
            html += "<tr><td><a href='" + token + "'><code>" + (token === "/" ? "/" : "&lt;" + token + "&gt;") + "</code></a></td><td>" + description + "</td></tr>"
        }
        html += "<tr><td>&nbsp;</td><td><a href='" + (root.showExtras ? "showfewer" : "showmore") + "'>" + (root.showExtras ? i18n("Show Fewer") : i18n("Show More")) + "</a></td></tr>"
        html += "</table>"
        return html
    }

    QQC.Label {
        objectName: "placeholderTableLabel"
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        textFormat: Text.RichText
        text: root.tableHtml
        onLinkActivated: function(link) { root.activateLink(link) }
    }
}
