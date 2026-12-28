/* SPDX-FileCopyrightText: 2025 Noah Davis <noahadvs@gmail.com>
 * SPDX-License-Identifier: LGPL-2.0-or-later
 */

import QtQuick.Templates as T
import org.specrust.private

T.Action {
    enabled: SpecRustCore.videoMode
    icon.name: "media-record"
    text: i18nc("@action start recording", "Record")
    onTriggered: contextWindow.accept()
}
