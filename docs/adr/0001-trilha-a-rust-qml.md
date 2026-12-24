# ADR-0001: Trilha A — Rust-first com casca QML via CXX-Qt

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

Migrar toda a lógica do Spectacle (captura, seleção, exportação, gravação, OCR, configuração, CLI, D-Bus, atalhos) para Rust, mantendo QML/Kirigami e formulários `.ui` como casca de apresentação via CXX-Qt. A UI nativa 100% Rust fica na Trilha B (F9–F12), opcional e posterior à paridade da Trilha A.

## Justificativa / evidência

Preserva pixel a pixel a interface e integrações KDE; permite migração incremental com o binário C++ como oráculo. Custo: o binário continua linkando Qt 6/KF6.
