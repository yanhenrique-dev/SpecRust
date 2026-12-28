/*
 *  SPDX-FileCopyrightText: 2025 Jhair Paris <dev@jhairparis.com>
 *
 *  SPDX-License-Identifier: LGPL-2.0-or-later
 */

import QtQuick.Templates as T
import org.specrust.private

T.Action {
    enabled: !SpecRustCore.videoMode &&
             SpecRustCore.ocrAvailable &&
             SpecRustCore.ocrStatus !== 1
    icon.name: "document-scan"
    text: i18nc("@action", "Extract Text")
    onTriggered: SpecRustCore.startOcrExtraction()
}
