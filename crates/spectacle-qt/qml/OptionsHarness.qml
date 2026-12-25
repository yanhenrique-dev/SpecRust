import QtQuick
import QtQuick.Layouts
import org.kde.spectacle.private 1.0

// Instancia os componentes QML restantes da F3 (colunas de opções, caixa de
// atalhos e botão de nova captura) dentro de um CaptureWindow real.
Item {
    width: 640
    height: 640

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        CaptureOptions {
            Layout.fillWidth: true
        }

        RecordOptions {
            Layout.fillWidth: true
        }

        RowLayout {
            Layout.fillWidth: true
            ShortcutsTextBox {}
            NewScreenshotToolButton {}
            HelpMenuButton {}
        }

        Item {
            Layout.fillHeight: true
        }
    }
}
