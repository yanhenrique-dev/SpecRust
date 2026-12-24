# ADR-0002: CXX-Qt 0.10 + qt-shim mínimo

- **Status:** Aceita (validada pelo spike F0)
- **Data:** 2026-12-24

## Decisão

Usar `cxx-qt 0.10`/`cxx-qt-lib 0.10` com Qt 6.12.1 do sistema. Tipos externos sem equivalente Rust (KQuickImageEditor, KIO, KNotification, QMenu/QQuickView, diálogos, KShortcutsEditor, Purpose) ficam em `qt-shim/`, sem regra de negócio. Meta: ≤ 1.500 linhas C++.

## Justificativa / evidência

Spike `spikes/cxx-qt-hello` (CXX-Qt 0.10 + Qt 6.12.1 + Kirigami) carregou QML/Kirigami e chamou objeto Rust em modo offscreen (`fixtures/spikes/cxx-qt-hello.log`). Spike `spikes/menu-shim` provou QQuickView + QMenu C++ ancorado a botão QML com `visible=true`, 4 ações e trigger (`fixtures/spikes/menu-shim.log`).
