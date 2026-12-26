# F8 — Status (início): main/AppActor, dual-run e cutover

- **Data:** 2026-12-26
- **Escopo iniciado:** F8.1 — crate puro `crates/spectacle-app` (`#![forbid(unsafe_code)]`), ator `AppActor` que consome `ActivationPlan` (CLI/encaminhamento KDBusService), `IpcEvent` (`org.kde.Spectacle`/FDO Application) e ativações de atalho/desktop actions (`ShortcutEffect`), traduzindo tudo em comandos de runtime (`AppCommand`) sem Qt/IO.
- **Situação:** 8 testes unitários verdes; binário/main real (QML/CXX-Qt + backends de captura/gravação/exportação), dual-run e empacotamento/cutover ainda pendentes.

- **Situação (F8.2):** binário/main `spectacle` criado em `crates/spectacle-qt/src/bin/spectacle.rs` ligando `AppActor` + `EventQueue` + `KDBusService`/`org.kde.Spectacle` ao `SpectacleCore`/QML/CXX-Qt (via `main_runtime.cpp`/`main_runtime.rs`). CLI (`--version`/`--help`/erros), instância única/encaminhamento de ativação, gdbus `OpenWithoutScreenshot`, `--new-instance`, abertura do DialogPage (QML real offscreen) e handlers de captura/gravação/edição existente passam pelo ator; probe em `scripts/f82_main_probe.sh`/`fixtures/spikes/spectacle-main-probe.log`. Captura real de pixels/gravação/exportação pelo AppCommand ainda é stub no `SpectacleCore` (próxima frente F8.3), assim como dual-run, empacotamento e cutover.

- **Situação (F8.3):** `AppCommand::Capture` executado de ponta a ponta: `capture_flow::capture` usa `KWinBackend` (ScreenShot3/2; workspace/ativa/tela/janela/interativo conforme `GrabMode`) ou fallback determinístico `SPECTACLE_CAPTURE_FAKE=1`; o frame RGBA é convertido em `QImage` com metadados e entregue ao `ExportManager` via `main_runtime::present_capture` — em GUI abre ViewerPage real com a imagem, em `Background`/`D-Bus` aplica `autoExportActions`/`exportImage` (PNG validado no probe). `StartRecording`/`FinishRecording` seguem para o `VideoPlatform`/KPipeWire runtime (fake validado via `SPECTACLE_RECORD_FAKE=1` + gdbus `RecordScreen`, tray/notificações existentes); `EditExisting` via `editExistingImage`. Melhorias de sistema no main: reset Unity Launcher no primário, registro best-effort dos 10 atalhos `KGlobalAccel` + thread de sinais `pressed` → `EventQueue`, saída automática após captura background e `allDone` via fechamento do viewer/export. `SPECTACLE_MAIN_PROBE_TIMEOUT_MS`/`--help`/`--version`/D-Bus/`--new-instance` cobertos em `fixtures/spikes/spectacle-main-probe.log`. Falta F8.4 (dual-run, empacotamento, cutover) e itens F7 restantes.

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

## Evidências F8.3

- `fixtures/spikes/spectacle-main-probe.log`:
  - captura GUI `SPECTACLE_CAPTURE_FAKE=1 spectacle -f` → `SPECTACLE_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 viewer=true`, `windows=1` (ViewerPage real);
  - captura background `--background -f -o .../capture-bg.png` → `backend=fake ok=true viewer=false`, `SPECTACLE_MAIN_PROBE result=background commands=1 windows=0`, arquivo `PNG image data, 320 x 200, 8-bit/color RGBA`;
  - gravação fake `--dbus` + `gdbus org.kde.Spectacle.RecordScreen 0` → `SPECTACLE_MAIN_CMD start_recording mode=Screen`, `SPECTACLE_MAIN_PROBE result=timeout commands=1 events=1 recording=screen`;
  - `SPECTACLE_MAIN_KGLOBALACCEL unavailable=...` logado quando não há daemon, sem quebrar o main; `--new-instance`, gdbus `OpenWithoutScreenshot` e segunda instância `-l` continuam verdes.
- `capture_flow` teste unitário `fake_frame_has_expected_rgba_layout`; workspace **440 testes**; `cargo fmt --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Arquivos: `crates/spectacle-qt/src/capture_flow.rs`, `main_runtime.cpp/.rs`, `src/bin/spectacle.rs`, `core_factory.h`, `Cargo.toml` (+ `spectacle-capture-kwin`).

## Próximos passos F8

1. F8.4 — dual-run C++ × Rust, empacotamento/instalador (Arch/tarball/Flatpak/pacotes), cutover/rollback e itens F7 restantes (MNU/I18N/acessibilidade/tema).
2. Ajustes finais: overlay de região com imagem real (hoje captura interativa/region via KWin Screen fallback), delay animation + Unity progress, tray/launcher em sessão real, validação ao vivo KWin→PipeWire/encode.
