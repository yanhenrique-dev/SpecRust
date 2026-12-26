# F8 — Status (início): main/AppActor, dual-run e cutover

- **Data:** 2026-12-26
- **Escopo iniciado:** F8.1 — crate puro `crates/spectacle-app` (`#![forbid(unsafe_code)]`), ator `AppActor` que consome `ActivationPlan` (CLI/encaminhamento KDBusService), `IpcEvent` (`org.kde.Spectacle`/FDO Application) e ativações de atalho/desktop actions (`ShortcutEffect`), traduzindo tudo em comandos de runtime (`AppCommand`) sem Qt/IO.
- **Situação:** 8 testes unitários verdes; binário/main real (QML/CXX-Qt + backends de captura/gravação/exportação), dual-run e empacotamento/cutover ainda pendentes.

## Implementado (F8.1)

Arquivo: `crates/spectacle-app/src/lib.rs` (`spectacle-app` depende de `spectacle-ipc`, `spectacle-cli`, `spectacle-config`, `spectacle-capture`, `spectacle-domain`).

- `AppActor` com capacidades `GrabModeSet`/`ShutterModes`, estado de gravação (`recording: Option<RecordingMode>`) e métodos:
  - `handle_activation_args(arguments, working_directory, settings)` — parse via `spectacle_cli::parse_argv`; `Help`/`HelpAll`/`Version`/`Author`/`License` → `PrintAndQuit`; `Run(cli)` → `resolve` (com `-E` relativo ao working dir e checagem de existência) → `handle_plan`. Erros de parse retornam `AppError::Parse` com a mensagem no formato `QCommandLineParser`.
  - `handle_plan(plan, settings)` — gravação ativa → `FinishRecording` (regra de `SpectacleCore::activate`); `Quit`/`EditExisting`/`OpenDialog`/`DbusOnly`/`CaptureImage`/`RecordVideo` mapeados para `AppCommand`.
  - `handle_ipc_event` — `DbusCommand` resolvido contra `Settings` (`ResolvedCommand`) → captura/gravação/abrir GUI (`StartAgent` incluído); `ActivationRequest` → `handle_activation_args`; `OpenRequest` → `OpenUris`; `ActionRequest` → `handle_action`.
  - `handle_action(action_name, settings)` — `ShortcutEffect` de `ShortcutActions`/`activateAction`: toggle de gravação, capturas (modo → `GrabMode` via `resolve_grab_mode`), gravação com `videoIncludePointer`, `OpenWithoutScreenshot`, `_launch`/desconhecido no-op.
  - `drain_queue(&EventQueue, settings)` consome a fila FIFO do `spectacle-ipc` mantendo ordem.
- `AppCommand`: `Capture`, `StartRecording`, `FinishRecording`, `OpenDialog`, `EditExisting`, `OpenUris`, `PrintAndQuit`, `Quit`.

## Evidências F8.1

- `fixtures/spikes/spectacle-app-crate.log`: `cargo test -p spectacle-app` — **8 passed, 0 failed** (`activation_args_capture_and_help`, `activation_while_recording_finishes_recording`, `dbus_commands_map_to_commands_with_resolved_settings`, `start_agent_and_open_without_screenshot_open_dialog`, `action_shortcuts_capture_record_and_toggle`, `activation_forwarded_command_line_uses_cli_plan`, `open_request_and_queue_drain_preserve_order`, `activation_record_video_and_edit_existing`).
- Workspace **439 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.

## Próximos passos F8

1. F8.2 — binário `spectacle`/main com QApplication + QML/CXX-Qt: wiring `AppActor` → `SpectacleCore`/`CaptureWindow`/exportação/gravação reais, `EventQueue` no thread principal, `--dbus`/`--new-instance`/serviço D-Bus, single-instance, tray/launcher, atalhos KGlobalAccel.
2. F8.3 — dual-run C++ × Rust, empacotamento/instalador, cutover/rollback.
