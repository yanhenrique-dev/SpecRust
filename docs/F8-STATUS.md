# F8 — Status (início): main/AppActor, dual-run e cutover

- **Data:** 2026-12-26
- **Escopo iniciado:** F8.1 — crate puro `crates/spectacle-app` (`#![forbid(unsafe_code)]`), ator `AppActor` que consome `ActivationPlan` (CLI/encaminhamento KDBusService), `IpcEvent` (`org.kde.Spectacle`/FDO Application) e ativações de atalho/desktop actions (`ShortcutEffect`), traduzindo tudo em comandos de runtime (`AppCommand`) sem Qt/IO.
- **Situação:** 8 testes unitários verdes; binário/main real (QML/CXX-Qt + backends de captura/gravação/exportação), dual-run e empacotamento/cutover ainda pendentes.

- **Situação (F8.2):** binário/main `spectacle` criado em `crates/spectacle-qt/src/bin/spectacle.rs` ligando `AppActor` + `EventQueue` + `KDBusService`/`org.kde.Spectacle` ao `SpectacleCore`/QML/CXX-Qt (via `main_runtime.cpp`/`main_runtime.rs`). CLI (`--version`/`--help`/erros), instância única/encaminhamento de ativação, gdbus `OpenWithoutScreenshot`, `--new-instance`, abertura do DialogPage (QML real offscreen) e handlers de captura/gravação/edição existente passam pelo ator; probe em `scripts/f82_main_probe.sh`/`fixtures/spikes/spectacle-main-probe.log`. Captura real de pixels/gravação/exportação pelo AppCommand ainda é stub no `SpectacleCore` (próxima frente F8.3), assim como dual-run, empacotamento e cutover.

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

## Evidências F8.2

- `fixtures/spikes/spectacle-main-probe.log` (`scripts/f82_main_probe.sh`):
  - `target/debug/spectacle --version` → `spectacle 2.0.0 (base Spectacle 6.8.80)`, exit 0;
  - `--help` imprime `Usage: target/debug/spectacle [options]`; `--bogus` → `Unknown option 'bogus'.`, exit 1;
  - primário `--dbus` sob `dbus-run-session` + offscreen: `SPECTACLE_MAIN_READY primary=true unique=org.kde.spectacle public=org.kde.Spectacle`, `gdbus org.kde.Spectacle.OpenWithoutScreenshot` e segunda instância `-l` encaminhada → `SPECTACLE_MAIN_CMD open_dialog` (2x), `SPECTACLE_MAIN_PROBE result=timeout commands=2 events=2 dialogs=true windows=1 primary=true recording=none`;
  - `--new-instance -l`: `SPECTACLE_MAIN_READY primary=false new_instance=true`, `SPECTACLE_MAIN_CMD open_dialog`, `dialogs=true windows=1`, exit 0.
- `cargo build -p spectacle-qt --bin spectacle` ok; workspace **439 testes**; fmt/clippy limpos.
- Arquivos: `crates/spectacle-qt/src/bin/spectacle.rs`, `src/main_runtime.rs`, `main_runtime.cpp`, `core_factory.h`, `capture_window.cpp` (`spectacle_qt_shared_qml_engine`), `Cargo.toml` (+ `spectacle-app`/`spectacle-capture`/`spectacle-cli`).

## Próximos passos F8

1. F8.3 — handlers reais de `AppCommand::Capture`/`StartRecording`/`FinishRecording`/`EditExisting` no `SpectacleCore` (captura KWin/XCB, overlay/viewer com imagem real, gravação/exportação), tray/launcher/atalhos e fechamento `allDone`.
2. F8.4 — dual-run C++ × Rust, empacotamento/instalador, cutover/rollback e itens F7 restantes (MNU/I18N/acessibilidade/tema).
