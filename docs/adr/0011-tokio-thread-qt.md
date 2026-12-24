# ADR-0011: Tokio + thread Qt com entrega de eventos enfileirada

- **Status:** Aceita
- **Data:** 2026-12-24

## Decisão

A thread principal Qt é a única que toca QObject/QML/janelas/clipboard/diálogos. O `AppActor` roda em runtime Tokio; eventos chegam à UI via `QMetaObject::invokeMethod`/canais; I/O bloqueante em `spawn_blocking`/threads dedicadas.

## Justificativa / evidência

Evita travar o event loop e condições de corrida em QObjects.
