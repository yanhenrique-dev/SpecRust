# ADR-0003: KQuickImageEditor 0.7 permanece biblioteca externa na Trilha A

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

A anotação continua usando KQuickImageEditor 0.7.0.1 (11.261 linhas C++/H/QML/GLSL) via bridge C++; o Rust orquestra documento, sincronização, crop, undo/redo e fluxo de exportação. O porte do motor para Rust pertence à Trilha B (F10).

## Justificativa / evidência

Risco/benefício: reescrever 11,3 mil linhas antes da paridade atrasaria a entrega sem ganho de interface.
