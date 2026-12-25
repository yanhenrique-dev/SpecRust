#pragma once

#include <QList>
#include <QStringList>
#include <cstddef>

// Mostra (assíncrono, ancorado no item) um QMenu filho do owner com as ações
// descritas. Codificação das entradas:
// - texto começando com "\x01section:" -> addSection(resto do texto)
// - texto "\x01separator"              -> addSeparator()
// - demais                             -> QAction com o texto
// checked: -1 não verificável, 0 desmarcado, 1 marcado. enabled: 0 desabilitado.
// kind: 0 menu normal; 1 menu de contexto de texto (ajusta visibilidade/
// habilitação a partir das propriedades do editor e invoca undo/redo/cut/
// copy/paste/remove/selectAll no editor ao disparar).
// Ao disparar uma ação, invoca no owner: menuActionTriggered(int, int)
// (índice na lista de entradas, estado marcado). Ao fechar, invoca menuClosed().
void spectacle_qt_popup_menu(std::size_t owner,
                             std::size_t anchor,
                             int kind,
                             const QStringList &texts,
                             const QList<int> &checked,
                             const QList<int> &enabled);

// Cria o QApplication (uma única vez, vazado de propósito para a vida do
// processo) e executa seu event loop. Necessário para QWidget/QMenu.
std::size_t spectacle_qt_create_application();
int spectacle_qt_application_exec(std::size_t app);

// Esconde o menu criado para o owner, se houver.
void spectacle_qt_hide_menu(std::size_t owner);
