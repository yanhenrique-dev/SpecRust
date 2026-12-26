#pragma once

#include <QList>
#include <QStringList>
#include <cstddef>

class QWindow;

// Mostra (assíncrono, ancorado no item) um QMenu filho do owner com as ações
// descritas. Codificação das entradas:
// - texto começando com "\x01section:" -> addSection(resto do texto)
// - texto "\x01separator"              -> addSeparator()
// - texto "\x01submenu:<ícone>|<título>" -> submenu (\x01endsubmenu encerra)
// - texto "\x01subitem:<texto>"         -> ação dentro do submenu aberto
// - texto "\x01delay:<segundos>"        -> QWidgetAction com label "Delay:" +
//   QDoubleSpinBox 0–999 s, 1 casa, passo 1, "No Delay"; alterações invocam
//   delayChanged(double) no owner
// - demais                             -> QAction com o texto
// checked: -1 não verificável, 0 desmarcado, 1 marcado. enabled: 0 desabilitado.
// tooltips: texto de dica por entrada (vazio = sem dica).
// shortcuts: atalhos por entrada separados por ", " (vazio = sem atalho).
// kind: 0 menu normal; 1 menu de contexto de texto (ajusta visibilidade/
// habilitação a partir das propriedades do editor e invoca undo/redo/cut/
// copy/paste/remove/selectAll no editor ao disparar).
// Ações checkable mantêm o menu aberto (repopula via popup do owner).
// Ao disparar uma ação, invoca no owner: menuActionTriggered(int, int)
// (índice na lista de entradas, estado marcado). Ao fechar, invoca menuClosed().
void spectacle_qt_popup_menu(std::size_t owner,
                             std::size_t anchor,
                             int kind,
                             const QStringList &texts,
                             const QList<int> &checked,
                             const QList<int> &enabled,
                             const QStringList &tooltips,
                             const QStringList &shortcuts);

// Cria o QApplication (uma única vez, vazado de propósito para a vida do
// processo) e executa seu event loop. Necessário para QWidget/QMenu.
std::size_t spectacle_qt_create_application();
int spectacle_qt_application_exec(std::size_t app);

// Esconde o menu criado para o owner, se houver.
void spectacle_qt_hide_menu(std::size_t owner);

// Wayland: aplica as propriedades _q_waylandPopupAnchorRect/Anchor/Gravity/
// ConstraintAdjustment na janela do menu (X11/offscreen: calcula o ponto
// global a partir do item âncora e reposiciona se estourar a tela).
// Janela QQuickWindow/QWindow que ancorou o último menu aberto (usada como
// parent transiente dos diálogos da ajuda/erro e para o topmost em fullscreen).
QWindow *spectacle_qt_menu_anchor_window();
