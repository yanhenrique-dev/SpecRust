# F8 — Status (início): main/AppActor, dual-run e cutover

- **Data:** 2026-12-26
- **Escopo iniciado:** F8.1 — crate puro `crates/spectacle-app` (`#![forbid(unsafe_code)]`), ator `AppActor` que consome `ActivationPlan` (CLI/encaminhamento KDBusService), `IpcEvent` (`org.kde.Spectacle`/FDO Application) e ativações de atalho/desktop actions (`ShortcutEffect`), traduzindo tudo em comandos de runtime (`AppCommand`) sem Qt/IO.
- **Situação:** 8 testes unitários verdes; binário/main real (QML/CXX-Qt + backends de captura/gravação/exportação), dual-run e empacotamento/cutover ainda pendentes.

- **Situação (F8.2):** binário/main `spectacle` criado em `crates/spectacle-qt/src/bin/spectacle.rs` ligando `AppActor` + `EventQueue` + `KDBusService`/`org.kde.Spectacle` ao `SpectacleCore`/QML/CXX-Qt (via `main_runtime.cpp`/`main_runtime.rs`). CLI (`--version`/`--help`/erros), instância única/encaminhamento de ativação, gdbus `OpenWithoutScreenshot`, `--new-instance`, abertura do DialogPage (QML real offscreen) e handlers de captura/gravação/edição existente passam pelo ator; probe em `scripts/f82_main_probe.sh`/`fixtures/spikes/spectacle-main-probe.log`. Captura real de pixels/gravação/exportação pelo AppCommand ainda é stub no `SpectacleCore` (próxima frente F8.3), assim como dual-run, empacotamento e cutover.

- **Situação (F8.3):** `AppCommand::Capture` executado de ponta a ponta: `capture_flow::capture` usa `KWinBackend` (ScreenShot3/2; workspace/ativa/tela/janela/interativo conforme `GrabMode`) ou fallback determinístico `SPECTACLE_CAPTURE_FAKE=1`; o frame RGBA é convertido em `QImage` com metadados e entregue ao `ExportManager` via `main_runtime::present_capture` — em GUI abre ViewerPage real com a imagem, em `Background`/`D-Bus` aplica `autoExportActions`/`exportImage` (PNG validado no probe). `StartRecording`/`FinishRecording` seguem para o `VideoPlatform`/KPipeWire runtime (fake validado via `SPECTACLE_RECORD_FAKE=1` + gdbus `RecordScreen`, tray/notificações existentes); `EditExisting` via `editExistingImage`. Melhorias de sistema no main: reset Unity Launcher no primário, registro best-effort dos 10 atalhos `KGlobalAccel` + thread de sinais `pressed` → `EventQueue`, saída automática após captura background e `allDone` via fechamento do viewer/export. `SPECTACLE_MAIN_PROBE_TIMEOUT_MS`/`--help`/`--version`/D-Bus/`--new-instance` cobertos em `fixtures/spikes/spectacle-main-probe.log`. Falta F8.4 (dual-run, empacotamento, cutover) e itens F7 restantes.

- **Situação (F8.4):** empacotamento/instalador e cutover/rollback documentados e testados: `packaging/install.sh` instala binário, `.desktop` materializado (9 ações/Exec), `spectacle.notifyrc`, AppStream, service D-Bus/systemd, docs e 58 locales `.mo` em `PREFIX`/`DESTDIR` com `install-manifest.txt` (SHA-256); `packaging/uninstall.sh` remove pelo manifesto; `packaging/build_tarball.sh` gera tarball + `.sha256`; `docs/CUTOVER-ROLLBACK.md` define dual-run, pacote `spectacle-rs` separado (sem conflitar com C++ até o release final) e rollback preservando o `spectaclerc` compatível. Evidência em `fixtures/spikes/f84-package-probe.log`; `PKG-03/04/07/09/13` verdes, `PKG-01/02/11/12` parciais (falta CI/release workflow, ícones, reinstalação C++ real, changelog).

- **Situação (F8.5):** release/assets/CI e dual-run: `.github/workflows/release.yml` (build limpo, testes, tarball, SBOM, SHA-256, smoke test do binário instalado) + `scripts/generate_sbom.py` (CycloneDX 1.4 com 164 componentes do `Cargo.lock`); `packaging/arch/PKGBUILD` e `packaging/flatpak/org.kde.spectacle.rust.yml` validados por sintaxe/YAML; ícones (SVG do app + 3 WebP de gravação, pulse animado), `LICENSES/GPL-2.0-or-later.txt`, `LICENSES/THIRD-PARTY.md` e `CHANGELOG.md` criados e instalados; `scripts/dual_run_probe.sh` compara C++ 6.8.4 instalado × Rust 2.0.0 (`cli_probe` 20/0, `spectacle-config` 30 testes, help smoke). `PKG-05`/`PKG-12` verdes; `PKG-01/02/06/08/10/11/14` parciais (workflows/PKGBUILD/Flatpak não executados em CI/ambiente Arch/Flatpak real, textos completos de licenças de terceiros fora do repo).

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

## Evidências F8.4

- `fixtures/spikes/f84-package-probe.log`: instalação em destdir temporário (`total_files=68`, `locales=58`), binário ELF, 9 `Exec=` do `.desktop`, service D-Bus `Name=org.kde.spectacle`, `spectacle --version` → `spectacle 2.0.0 (base Spectacle 6.8.80)`, uninstall → `remaining_files=0`, tarball `spectacle-rs-2.0.0-x86_64.tar.gz` + SHA-256.
- Arquivos: `packaging/install.sh`, `packaging/uninstall.sh`, `packaging/build_tarball.sh`, `docs/CUTOVER-ROLLBACK.md`.
- Matriz: **PKG 5/14** (`PKG-03`, `PKG-04`, `PKG-07`, `PKG-09`, `PKG-13`), total **324/495**.

## Evidências F8.5

- `fixtures/spikes/f84-release-assets.log`: SBOM CycloneDX 1.4 (`components=164`), YAML de CI/release/Flatpak válido, PKGBUILD/scripts `bash -n`, ícone SVG + 3 WebP (pulse animado 256x256), GPL-2.0 + THIRD-PARTY + CHANGELOG.
- `fixtures/spikes/f84-dual-run.log`: C++ `/usr/bin/spectacle --version` (`spectacle 6.8.4`) vs Rust (`spectacle 2.0.0 (base Spectacle 6.8.80)`), `cli_probe` **20/0**, `spectacle-config` **30 passed**, `spectacle --help` exit 0.
- `fixtures/spikes/f84-package-probe.log`: instalador com 75 arquivos (58 locales, 4 ícones, 2 licenças, docs/manifesto), uninstall deixa 0 arquivos, tarball+SHA-256.
- Matriz: **326/495 verdes** (PKG **7/14**: `PKG-03/04/05/07/09/12/13`; parciais `PKG-01/02/06/08/10/11/14`).

## Próximos passos F8

1. F8.6 — fechar PKG parciais (executar release workflow em CI real, `makepkg`/Flatpak build reais, licenças completas de terceiros, rollback com reinstalação C++), overlay de região com imagem real e validação KWin→PipeWire ao vivo.
2. Itens F7 restantes: SYS-16/17/19/21/23 (sessão sem restauração, activation token, fallback ícone, categoria de log, ícone de janela).
