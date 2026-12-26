/*
 *  SPDX-FileCopyrightText: 2022 Marco Martin <mart@kde.org>
 *
 *  SPDX-License-Identifier: LGPL-2.0-or-later
 */

import QtQuick
import QtQuick.Layouts
import org.kde.kquickimageeditor
import org.kde.spectacle.private

AnnotationViewport {
    id: root

    document: SpectacleCore.annotationDocument
    viewportRect: Qt.rect(0, 0, width, height)

    onPressedChanged: if (pressed) {
        if (textTool.shouldShow) {
            textTool.forceActiveFocus(Qt.MouseFocusReason);
        }
    }

    Item {
        x: -root.viewportRect.x
        y: -root.viewportRect.y
        transformOrigin: Item.TopLeft
        TextTool {
            id: textTool
            viewport: root
        }
        AnnotationSelectionTool {
            id: selectionTool
            viewport: root
        }
        HoverOutline {
            viewport: root
            hidden: selectionTool.hovered || selectionTool.dragging
        }
    }

    Keys.onPressed: (event) => {
        // KQuickImageEditor 0.7 remove o item selecionado com Delete; o
        // Spectacle também aceita Backspace (exceto durante edição de texto).
        if (event.key === Qt.Key_Backspace
            && !textTool.shouldShow
            && root.document
            && root.document.selectedItem.hasSelection) {
            root.document.deleteSelectedItem()
            event.accepted = true
        }
    }

    Shortcut {
        enabled: root.enabled
        sequences: [StandardKey.Undo]
        onActivated: root.document.undo()
    }
    Shortcut {
        enabled: root.enabled
        sequences: [StandardKey.Redo]
        onActivated: root.document.redo()
    }
}
