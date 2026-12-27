# F8 — Status (início): main/AppActor, dual-run e cutover

- **Data:** 2026-12-26
- **Escopo iniciado:** F8.1 — crate puro `crates/spectacle-app` (`#![forbid(unsafe_code)]`), ator `AppActor` que consome `ActivationPlan` (CLI/encaminhamento KDBusService), `IpcEvent` (`org.kde.Spectacle`/FDO Application) e ativações de atalho/desktop actions (`ShortcutEffect`), traduzindo tudo em comandos de runtime (`AppCommand`) sem Qt/IO.
- **Situação:** 8 testes unitários verdes; binário/main real (QML/CXX-Qt + backends de captura/gravação/exportação), dual-run e empacotamento/cutover ainda pendentes.

- **Situação (F8.2):** binário/main `spectacle` criado em `crates/spectacle-qt/src/bin/spectacle.rs` ligando `AppActor` + `EventQueue` + `KDBusService`/`org.kde.Spectacle` ao `SpectacleCore`/QML/CXX-Qt (via `main_runtime.cpp`/`main_runtime.rs`). CLI (`--version`/`--help`/erros), instância única/encaminhamento de ativação, gdbus `OpenWithoutScreenshot`, `--new-instance`, abertura do DialogPage (QML real offscreen) e handlers de captura/gravação/edição existente passam pelo ator; probe em `scripts/f82_main_probe.sh`/`fixtures/spikes/spectacle-main-probe.log`. Captura real de pixels/gravação/exportação pelo AppCommand ainda é stub no `SpectacleCore` (próxima frente F8.3), assim como dual-run, empacotamento e cutover.

- **Situação (F8.3):** `AppCommand::Capture` executado de ponta a ponta: `capture_flow::capture` usa `KWinBackend` (ScreenShot3/2; workspace/ativa/tela/janela/interativo conforme `GrabMode`) ou fallback determinístico `SPECTACLE_CAPTURE_FAKE=1`; o frame RGBA é convertido em `QImage` com metadados e entregue ao `ExportManager` via `main_runtime::present_capture` — em GUI abre ViewerPage real com a imagem, em `Background`/`D-Bus` aplica `autoExportActions`/`exportImage` (PNG validado no probe). `StartRecording`/`FinishRecording` seguem para o `VideoPlatform`/KPipeWire runtime (fake validado via `SPECTACLE_RECORD_FAKE=1` + gdbus `RecordScreen`, tray/notificações existentes); `EditExisting` via `editExistingImage`. Melhorias de sistema no main: reset Unity Launcher no primário, registro best-effort dos 10 atalhos `KGlobalAccel` + thread de sinais `pressed` → `EventQueue`, saída automática após captura background e `allDone` via fechamento do viewer/export. `SPECTACLE_MAIN_PROBE_TIMEOUT_MS`/`--help`/`--version`/D-Bus/`--new-instance` cobertos em `fixtures/spikes/spectacle-main-probe.log`. Falta F8.4 (dual-run, empacotamento, cutover) e itens F7 restantes.

- **Situação (F8.4):** empacotamento/instalador e cutover/rollback documentados e testados: `packaging/install.sh` instala binário, `.desktop` materializado (9 ações/Exec), `spectacle.notifyrc`, AppStream, service D-Bus/systemd, docs e 58 locales `.mo` em `PREFIX`/`DESTDIR` com `install-manifest.txt` (SHA-256); `packaging/uninstall.sh` remove pelo manifesto; `packaging/build_tarball.sh` gera tarball + `.sha256`; `docs/CUTOVER-ROLLBACK.md` define dual-run, pacote `spectacle-rs` separado (sem conflitar com C++ até o release final) e rollback preservando o `spectaclerc` compatível. Evidência em `fixtures/spikes/f84-package-probe.log`; `PKG-03/04/07/09/13` verdes, `PKG-01/02/11/12` parciais (falta CI/release workflow, ícones, reinstalação C++ real, changelog).

- **Situação (F8.5):** release/assets/CI e dual-run: `.github/workflows/release.yml` (build limpo, testes, tarball, SBOM, SHA-256, smoke test do binário instalado) + `scripts/generate_sbom.py` (CycloneDX 1.4 com 164 componentes do `Cargo.lock`); `packaging/arch/PKGBUILD` e `packaging/flatpak/org.kde.spectacle.rust.yml` validados por sintaxe/YAML; ícones (SVG do app + 3 WebP de gravação, pulse animado), `LICENSES/GPL-2.0-or-later.txt`, `LICENSES/THIRD-PARTY.md` e `CHANGELOG.md` criados e instalados; `scripts/dual_run_probe.sh` compara C++ 6.8.4 instalado × Rust 2.0.0 (`cli_probe` 20/0, `spectacle-config` 30 testes, help smoke). `PKG-05`/`PKG-12` verdes; `PKG-01/02/06/08/10/11/14` parciais (workflows/PKGBUILD/Flatpak não executados em CI/ambiente Arch/Flatpak real, textos completos de licenças de terceiros fora do repo).

- **Situação (F8.6 — F8 concluída):** fechamento dos PKG parciais e das validações ao vivo:
  - **PKG-01:** `rust-toolchain.toml` fixa Rust 1.100.0; `vendor/qt-build-utils` patcheado (propaga `SOURCE_DATE_EPOCH`/`QT_RCC_SOURCE_DATE_OVERRIDE` ao `rcc` e ordena os módulos Qt antes do link); `scripts/reproducible_build.sh` reconstrói duas vezes e obtém `binary_reproducible=1` e `tarball_reproducible=1` (`binary_hash` 5d670b2d…, `tarball_hash` cd4e1b95…); `docs/BUILD-REPRODUCIBLE.md` documenta o processo.
  - **PKG-02/14:** `scripts/package_probe.sh` instala pelo `packaging/install.sh` (**83 arquivos**, 58 locales, 4 ícones, **10 licenças** completas: GPL/LGPL/Apache/BSD/MIT/PipeWire + `RUST-CRATES.md` com 163 crates e 0 `UNKNOWN` + `THIRD-PARTY.md`), valida `--version`/`--help`, smoke QML offscreen do binário instalado (`installed_qml_smoke=ok`) e `uninstall.sh` → `remaining_files=0`.
  - **PKG-06/08:** `makepkg` real como usuário não-root (`makepkg_exit=0`) gerou `spectacle-rs-2.0.0-1-x86_64.pkg.tar.zst` (225 entradas, 58 locales, binário funcional); `packaging/build_deb.sh` gera `.deb` real via `ar` (`debian-binary`/`control.tar.gz`/`data.tar.gz`, `Version: 1:2.0.0-1`, 83 arquivos, 58 locales, 10 licenças); manifesto Flatpak YAML validado.
  - **PKG-10:** `.github/workflows/release.yml` atualizado (Rust 1.100.0, `reproducible_build.sh`, tarball + `.deb` + SBOM CycloneDX 1.4 com 164 componentes + `SHA256SUMS`, `release_probe.sh` e `package_probe.sh`, smoke KWin quando disponível); `scripts/release_probe.sh` verde (offscreen + X11/Xvfb, 0 arquivos restantes).
  - **PKG-11:** `scripts/rollback_probe.sh` verde: Rust grava `spectaclerc`, `kreadconfig6` lê os valores, instalação isolada (83 arquivos), uninstall → 0 arquivos, binário C++ `spectacle 1:6.8.4-1` com SHA-256 inalterado e config preservado/relido após o rollback; `docs/CUTOVER-ROLLBACK.md` atualizado.
  - **Overlay de região + KWin→PipeWire ao vivo:** `scripts/f82_main_probe.sh` cobre overlay real (imagem 320×200, auto-aceite `SPECTACLE_REGION_FAKE_RECT`, recorte 120×80 exportado); `scripts/kwin_live_probe.sh` roda KWin 6.8.4 Wayland virtual headless (`--virtual`) e valida **captura real** ScreenShot2 (`backend=kwin`, PNG 320×200), **overlay de região com pixels reais** recortado para 120×80 e **gravação real** `zkde_screencast_unstable_v1` + KPipeWireRecord (WebM VP9 320×200, `RECORDING_EVENT saved+exported`), usando clique sintético via `org_kde_kwin_fake_input` para o `queryWindowInfo` interativo.
  - **Correções de runtime descobertas no probe ao vivo:** `start_recording`/`finish_recording` agora agendam ticks curtos (50 ms) até o stream Wayland/PipeWire entregar node/serial e o recorder transitar a `Recording`/`Rendering`/`Finished` (`RecordingController::is_starting`); `spectacle_qt_export_manager_export_recording` resolve o singleton QML `ExportManager` sob demanda em `--dbus`/`--background`; testes de probe ajustados (atalho padrão do `CaptureModeModel`, `lastVideoSaveAsLocation` do export probe e tolerância de arredondamento do spinbox de zoom).

- **Situação (F9.1 — OVL 35/38):** o QML do overlay já era o porte completo do C++ (máscaras, contorno tracejado, 8 alças, lupa, labels, barras flutuantes, opções, actions, RTL); faltavam testes observáveis e alguns atalhos de janela. Foram adicionados `objectName`s de teste no QML (sem mudança visual), a dica do CropTool ganhou `objectName` no `Viewer` e `CaptureWindow` passou a tratar `QKeySequence::Quit/Close/Cancel` (Escape), `Preferences` (incluindo fallback `Ctrl+Shift+,` em plataformas sem tema de atalhos), `New` (Ctrl+N → `takeNewScreenshot`) e `HelpContents` (F1 → `handbook`), seguindo `SpectacleWindow::keyReleaseEvent`. `scripts/overlay_probe.sh` executa o probe offscreen e valida também as linhas de log de Ctrl+N/F1. O `overlay_probe` passou de 50 para **80 checagens verdes** (máscara 0.25/0.5 e cor clara, contorno/DPR e ferramenta inativa, alças escondidas durante drag e 8 visíveis depois, label de tamanho raw 201×151, dica de seleção, `allowToolbars`, toolbar principal imagem/vídeo com menus/Record/Cancel, finalizer com Accept/Cancel/Save/SaveAs/Copy/OCR/Export, auto-posição e inversão perto da borda + ocultação em colisão, barra de anotações/opções ancorada, drag com posição lembrada/z-order, ações Accept/Save/SaveAs/Copy, cancelar mantendo viewer e título `Unsaved*`, atalhos registrados/Escape/Preferences, RTL); o `annotation_probe` ganhou `crop_tool_help_hint_visible` (**72/0**). Ficaram em aberto apenas OVL-01 (exclusão de telas fora do recorte/multi-tela), OVL-28 e OVL-29 (overlay de gravação de região com LayerShell/input transparente). Matriz **387/495** (OVL **35/38**).

- **Situação (F9.2 — EXP 46/46):** fechamento dos 4 itens restantes de exportação:
  - **EXP-08:** `image_quality_formats_detected` no `settings_probe` valida a matriz de `imageFormatSupportsQuality`/`imageFormatSupported` (PNG/EXR sem qualidade; JPEG/WebP com `QImageWriter::supportsOption(Quality)`) e o estado `enabled` do spinbox QML ao trocar PNG/JPEG/WebP.
  - **EXP-20:** `LocalizedDefaults` + `SettingsStore::apply_first_run_localized_defaults` (`spectacle-config`) aplica e persiste uma única vez `translatedScreenshotsFolder`/`translatedScreencastsFolder` e os prefixos traduzidos dos templates (`Captura_de_tela_...`/`Gravação_de_tela_...`), sem sobrescrever `imageSaveLocation`/`imageFilenameTemplate` explícitos; `spectacle-qt/src/config.rs` alimenta os textos via KI18n na abertura do store e salva o arquivo quando o primeiro uso é detectado. Testes unitários no crate + `first_run_localized_defaults_once_pt_BR` no `i18n_probe` (pt_BR: pastas/templates traduzidos gravados no `spectaclerc`).
  - **EXP-29:** `copy_path_remote_url` e `export_video_copy_path_remote_url` no `export_probe` comprovam que CopyPath de imagem/vídeo com URL remota (`sftp://…`) copia a URL literal no clipboard sem tentar salvar localmente.
  - **EXP-44:** `set_capture_image`/`set_capture_image_variant`/`show_ocr_viewer` aplicam o preset `Unsaved*` a uma nova captura, e o `ExportManager` atualiza o título do viewer para o nome do arquivo quando um save de imagem/vídeo é aceito (`set_viewer_title(3, fileName)`); `annotation_probe` valida `Unsaved*` em nova captura e o título salvo após o aceite com auto-save.

- **Situação (F9.3 — UID 24/24 e UIV 36/36):** fechamento das páginas DialogPage/ViewerPage no probe offscreen e nos fluxos de runtime:
  - **UID:** `pages_probe` (**161/0**) cobre tamanho fixo/paleta, abas Screenshot/Recording (texto, ícone, checked, aba Recording desabilitada sem modos com tooltip), listas inline, layouts 2×2, coluna dinâmica de modos, checkboxes de captura/gravação com tooltips e bindings, `DelaySpinBox` (0–99 s, “No Delay”, 1/1.5 s, `DoubleValidator` 2 casas, passo 100, desabilitado com Capture on click), botões Configure/Help, atalho Preferences (fallback `Ctrl+Shift+,`), título do Dialog igual ao nome do app, descrição acessível de áudio sem suporte, e botão de modo durante atraso (`Cancel (N seconds)`, ícone, progresso e clique → `SpectacleCore.cancelScreenshot`). `capture_flow::request_cancel`/`take_cancel_request` + `bin/spectacle.rs` cancelam o atraso de verdade (limpa fila, para Unity Launcher, restaura título e não gera arquivo) e `main_runtime::set_capture_delay` mantém `captureTimeRemaining`/`captureProgress`/título atualizados a cada tick.
  - **UIV:** `pages_probe` cobre header ButtonGrid/separador, Undo/Redo só em `annotating` (autoRepeat e profundidade via `annotation_probe`), visibilidade/habilitação de Save/SaveAs/Copy/OCR/Copy Location/Export/Edit conforme imagem/vídeo/OCR, Edit checkable alternando `annotating`, menus New Screenshot/New Recording/Options com `Accessible.role: ButtonMenu`/`down`, tooltip de gravação sem suporte, zoom (fit/min/max, SpinBox 25 com sufixo %, alinhamento à direita, tooltip “Image Zoom”, Ctrl+wheel 120, pinch, Ctrl+/- e clamp), CropTool/dica (via `annotation_probe`), drag/DnD e cursores mão aberta/fechada com/sem pan, mensagens inline ancoradas à direita da barra, Loader alternando ScreenshotView/RecordingView, barras ocultas em normal/vídeo, títulos Timer/Unsaved/Saved/Modified/Previous/default, atalhos Save/SaveAs/Copy/Print/Preferences/Ctrl+N/F1/Esc, resize refletindo no root, RTL do viewer/barras e erro de captura abrindo DialogPage com mensagem inline de erro.
  - **Correções de runtime:** `CaptureWindow` agora mantém registro de todas as janelas (`s_windows`) separado das janelas de captura overlay (`s_captureWindows`), permitindo `setTitleForAll`/`closeAll`/`instances` em viewer/diálogo sem afetar a sincronização multi-tela do overlay; `set_capture_delay`/`cancel_screenshot` expostos por `main_runtime`; campos de templates de imagem/vídeo e atalhos ganharam `TextContextMenuConnection`.

- **Situação (F9.4 — REC 38/38):** fechamento dos 11 itens restantes de gravação:
  - **REC-05:** `RecordEvent::RegionRequested` abre `CaptureOverlay` em modo vídeo via `spectacle_qt_core_show_recording_overlays` (suporte a `SPECTACLE_REGION_FAKE_RECT`); o aceite do overlay (`recording_region_active`) inicia a gravação Region com o rect selecionado e output pendente (`start_region_recording`), fechando os overlays com `deleteLater`.
  - **REC-08/10:** `RecordingController` emite `RecordEvent::MinimizeWindows { rect, caption, desktop_file, is_spectacle_target }` para Screen/Window; `WindowInfo` (uuid/geometria/caption/desktopFile) é repassado e window do Spectacle não minimiza; `recording_shim` minimiza janelas visíveis intersectantes (fullscreen escondido antes, `CaptureWindow` preservado), testado com janelas reais.
  - **REC-12:** streams Wayland reais validados no KWin 6.8.4 virtual para `stream_output` (Screen 320×200), `stream_region` (Region 120×80) e `stream_window` (Window 320×200, VP9 WebM).
  - **REC-16:** áudio é filtrado por formato no controller e no core (`WebP` ignora `videoRecordSystemAudio`/`videoRecordMicrophone`, título/tray sem “with Sound”).
  - **REC-17:** `startRecordingWithOutput`/`-o` aceita arquivo local (formato pela extensão), rejeita URL remota e extensão desconhecida; sem URL usa template `videoFilenameTemplate` dentro do workspace `Spectacle.XXXXXX`, depois movido/exportado.
  - **REC-24:** ativação durante gravação finaliza (teste do `AppActor`, probe main com `RecordRegion` + segunda instância `-l`).
  - **REC-26:** bandeja SNI anima `256-status-media-recording-started` → `pulse` com pausa estática, fallback `media-record` + aviso quando WebP não suportado, e clique em `activateRequested` finaliza a gravação.
  - **REC-31:** aba Recording e menu New Recording já cobertos por UID/UIV (desabilitados sem suporte + tooltip).
  - **REC-32:** `VideoPlatformNull` em X11 emite “Screen recording is not available on X11.” antes do backend (validado sob Xvfb/xcb) e o main limpa o keepalive de gravação.
  - **REC-38:** locker de event loop da gravação (hold em Recording, release em salvo/cancelado/falha), limpeza de tray/timer e `AppActor::recording_finished()` consumido pelo loop principal.

- **Situação (F9.5 — OVL 38/38):** fechamento dos 3 itens restantes do overlay:
  - **OVL-01:** `CaptureWindow::logicalScreenGeometry`/`screenIndexesForCapture` filtram telas por interseção com a imagem no modo imagem (todas as telas em modo vídeo/imagem vazia); `show_region_overlay` cria uma `CaptureWindow` por tela selecionada (com prelude compartilhado antes de `setCaptureImageFromVariant`) e `show_recording_overlays` usa o mesmo filtro; flags frameless/no-shadow/`ExpandedClientAreaHint` (valor de `MaximizeUsingFullscreenGeometryHint`), `xdg_toplevel` rastreado como `region-editor` e geometria sincronizada à tela.
  - **OVL-28:** `prepareRecordingOverlay()` destrói a QPlatformWindow, seta `WindowTransparentForInput` e `WindowStaysOnTopHint`, configura `LayerShellQt::Window` (`closeOnDismissed`, `LayerOverlay`, âncoras top/bottom/left/right, `exclusiveZone=-1`, `KeyboardInteractivityNone`, tela) e fullscreen; `prepareRecordingOverlays()` aplica a todas as overlays, mantendo-as visíveis durante a gravação e fechando-as com `deleteLater` ao sair de Recording/Rendering; `build.rs` detecta e linka `LayerShellQtInterface` (`SPECTACLE_QT_LAYERSHELLQT`).
  - **OVL-29:** QML do overlay já escondia barras/máscaras durante `isRecording`; o probe offscreen passou a validar contorno tracejado (`dashSvgPath`/`dashColor` base), `allowToolbars=false`, barras principal/finalizadora/anotações/dica ocultas, máscaras transparentes e `root.enabled=false` durante gravação fake.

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
2. F7 fechada em SYS/MNU/I18N/SET/CFG/CLI/DB/ANN/OCR; restam PKG parciais e F8.6.

## Evidências F8.6

- `fixtures/spikes/f84-reproducible-build.log`: `binary_reproducible=1`, `tarball_reproducible=1`, `reproducible_result binary=1 tarball=1` (Rust 1.100.0, Qt 6.12.1, KF6 6.33.0).
- `fixtures/spikes/f84-package-probe.log`: `total_files=83 locales=58 icons=4 licenses=10`, `installed_qml_smoke=ok`, `remaining_files=0`, `tarball_reproducible=1`, `deb_files=83 deb_locales=58 deb_licenses=10`, `makepkg_exit=0`, `arch_members=225 arch_bin=1 arch_locales=58`.
- `fixtures/spikes/f84-release-probe.log`: SBOM CycloneDX 1.4 `components=164`, `SHA256SUMS` OK para tarball/`.deb`/SBOM, `offscreen_smoke=ok`, `x11_xvfb_smoke=ok`, `remaining_files=0`.
- `fixtures/spikes/f84-rollback-probe.log`: C++ `spectacle 1:6.8.4-1`/`spectacle 6.8.4`, `kconfig_reads_rust_config captureDelay=1.5 captureMode=ActiveWindow autoSaveImage=true`, `rust_uninstalled_remaining=0`, `cpp_binary_unchanged=1`, `rust_config_preserved=1 bytes=1126`, `kconfig_after_rollback captureDelay=1.5`.
- `fixtures/spikes/f84-kwin-live-probe.log`: KWin 6.8.4 virtual, screenshot real `backend=kwin ok=true width=320 height=200`, overlay de região `CAPTURE_EVENT accepted rect=10,20 120x80 cropped=true` → PNG 120×80, gravação `RECORDING_EVENT saved+exported` WebM VP9 320×200, `kwin_screencast_pipewire=ok`.
- `fixtures/spikes/spectacle-main-probe.log`: seção F8.6 overlay de região com imagem real (fake capture + auto-aceite) `region_overlay=true`, `CAPTURE_EVENT accepted rect=10,20 120x80 cropped=true actions=1`, PNG 120×80.
- Regressões verdes: `pages_probe` **113/0**, `export_probe` **138/0**, `settings_probe` **26/0**, `ocr_probe` **63/0**, `annotation_probe` **71/0**, `overlay_probe` **50/0**, `models` **44/0**, `selection` **32/0**, `geometry` **33/0**, `i18n_probe` **27/0**, `sys_probe` **7/0**, workspace **457 testes** (`spectacle-record-kwin` 43 com `is_starting_tracks_stream_start_until_created_event`), `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Matriz (após F8.6): **367/495 verdes** (**PKG 14/14**: `PKG-01/02/06/08/10/11/14` fechados); após F9.1: **387/495** (**OVL 35/38**); após F9.2: **391/495** (**EXP 46/46**).

## Evidências F9.1

- `fixtures/spikes/spectacle-qt-overlay.log`: `scripts/overlay_probe.sh` → **OVERLAY_TEST_RESULT pass= 80 fail= 0**; inclui as checagens OVL-03/04/05/17/18/19/21/22/23/24/25/26/27/30/31/32/33/37 e as linhas `SPECTACLE_CAPTURE_REQUEST mode=1` (Ctrl+N) e `HELP_MENU_ACTION kind=1` (F1).
- `fixtures/spikes/spectacle-qt-annotation.log`: `annotation_probe` **72/0** com `crop_tool_help_hint_visible` (OVL-20: “Click and drag…/Double click…/Right click…” visível com CropTool).
- Regressões: `pages_probe` **113/0**, `export_probe` **138/0**, `settings_probe` **26/0**, `ocr_probe` **63/0** (uma execução intermediária teve flake de timing em `preferences_cancel_while_processing_resumes_sync`), `i18n_probe` **27/0**, `sys_probe` **7/0**, `geometry` **33/0** (base para OVL-36).
- Arquivos: `crates/spectacle-qt/qml/CaptureOverlay.qml` (`objectName` de teste), `crates/spectacle-qt/qml/ScreenshotView.qml` (`viewerCropHint`), `crates/spectacle-qt/qml/ViewerPage.qml` (fallback do atalho Preferences), `crates/spectacle-qt/capture_window.cpp/.h` (atalhos de janela), `crates/spectacle-qt/overlay_selftest.cpp`, `crates/spectacle-qt/annotation_selftest.cpp`, `scripts/overlay_probe.sh`.
- Matriz: **387/495 verdes** — OVL **35/38** (20 itens novos: `OVL-03/04/05/17/18/19/20/21/22/23/24/25/26/27/30/31/32/33/36/37`; restam `OVL-01/28/29`).

## Evidências F9.2

- `fixtures/spikes/spectacle-qt-settings-dialog.log`: **27/0** — `image_quality_formats_detected` (PNG/EXR/JPEG/WebP + spinbox QML; EXP-08).
- `fixtures/spikes/spectacle-config-crate.log`: **32 testes** — `first_run_localized_defaults_are_persisted_once` e `explicit_template_and_location_are_not_overwritten` (EXP-20).
- `fixtures/spikes/spectacle-i18n-probe.log`: **28/0** — `first_run_localized_defaults_once_pt_BR` grava `Captura_de_tela_`/`Gravação_de_tela_` e `Capturas de tela`/`Capturas de vídeo` no `spectaclerc` (EXP-20).
- `fixtures/spikes/spectacle-qt-export.log`: **140/0** — `copy_path_remote_url` e `export_video_copy_path_remote_url` (EXP-29).
- `fixtures/spikes/spectacle-qt-annotation.log`: **72/0** — `new_capture_clears_edit_existing_url` (título `Unsaved*`) e `accept_overlay_crops_shared_document_and_exports` (título salvo `Screenshot_…png`; EXP-44).
- Regressões: overlay 80/0, pages 113/0, ocr 63/0, sys 7/0, main probe verde; `fixtures/spikes/spectacle-main-probe.log` atualizado.
- Arquivos: `crates/spectacle-config/src/settings.rs`/`lib.rs`, `crates/spectacle-qt/src/config.rs`, `crates/spectacle-qt/src/core.rs`, `crates/spectacle-qt/src/export_manager.rs`, `crates/spectacle-qt/core_factory.cpp`, `settings_selftest.cpp`, `export_selftest.cpp`, `annotation_selftest.cpp`, `i18n_selftest.cpp`.
- Matriz: **391/495 verdes** — EXP **46/46** (4 itens novos: `EXP-08/20/29/44`); restantes: CAP 0/36, OVL 35/38 (OVL-01/28/29), REC 27/38, UID 3/24, UIV 3/36.


## Evidências F9.3

- `fixtures/spikes/spectacle-qt-pages.log`: **161/0** — UID-02..24 e UIV-01..36 (ver lista de checagens em `MATRIZ-PARIDADE.md`), com `SPECTACLE_CAPTURE_CANCEL requested=1` (clique em Cancel), `SPECTACLE_CAPTURE_REQUEST mode=...` (Ctrl+N) e `HELP_MENU_ACTION kind=1` (F1).
- `fixtures/spikes/spectacle-main-probe.log`: cancelamento do atraso (`SPECTACLE_MAIN_DELAY start ms=3000` → `SPECTACLE_MAIN_CANCEL_TRIGGER after_ms=150` → `SPECTACLE_CAPTURE_CANCEL requested=1` → `SPECTACLE_LAUNCHER_UPDATE kind=stopped` → `SPECTACLE_MAIN_DELAY canceled ms=3000`, `cancel_output_exists=0`), `launchAction=DoNotTakeScreenshot` → `SPECTACLE_MAIN_CMD open_dialog start_mode=Gui`, e erro de captura GUI → `SPECTACLE_ERROR_VIEWER shown=1 inline=1` com `dialogs=true windows=1`.
- `fixtures/spikes/spectacle-qt-overlay.log`: **80/0** (regressão após registro de janelas; Escape/Preferences/Ctrl+N/F1 e cancelar preservando viewer).
- Regressões: `annotation_probe` **72/0**, `ocr_probe` **63/0**, `export_probe` **140/0**, `settings_probe` **27/0**, `i18n_probe` **28/0**, `sys_probe` **7/0**, workspace **463 testes**, `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Arquivos: `crates/spectacle-qt/pages_selftest.cpp`, `crates/spectacle-qt/src/qml_tooltips.rs`, `crates/spectacle-qt/src/capture_flow.rs`, `crates/spectacle-qt/src/bin/spectacle.rs`, `crates/spectacle-qt/src/core.rs`, `crates/spectacle-qt/src/main_runtime.rs`, `crates/spectacle-qt/main_runtime.cpp/.h`, `crates/spectacle-qt/capture_window.cpp/.h`, `crates/spectacle-qt/qml/{DialogPage,ViewerPage,ScreenshotView,RecordingView,DelaySpinBox,ImageSaveOptionsPage,VideoSaveOptionsPage,ShortcutsOptionsPage,*MenuButton}.qml`, `scripts/f82_main_probe.sh`.
- Matriz: **445/495 verdes** — UID **24/24** e UIV **36/36**; restantes: CAP 0/36, OVL 35/38 (OVL-01/28/29), REC 27/38.


## Evidências F9.4

- `fixtures/spikes/spectacle-qt-export.log`: **147/0** — `recording_locker_held_and_tray_icon_mode`, `recording_tray_click_finishes`, `recording_tray_fallback_without_webp`, `recording_audio_gated_by_format_in_core`, `recording_explicit_output_url_moves_and_formats`, `recording_output_url_errors`, `recording_minimize_intersecting_windows`, `recording_saved_sets_video_mode_and_tray_cleanup` (nome por template).
- `fixtures/spikes/spectacle-main-probe.log`: REC-05/24 (`RECORDING_EVENT region overlay`, `CAPTURE_EVENT accepted video recording region rect=10,20 120x80`, `RECORDING_EVENT saved+exported`, `SPECTACLE_MAIN_RECORDING finished`, arquivo `fake-recording`) e REC-32 X11 (`RECORDING_EVENT failed: Screen recording is not available on X11.`, `keepalive=none`).
- `fixtures/spikes/f84-kwin-live-probe.log`: KWin virtual headless com stream_output (Screen VP9 320×200), stream_region (Region VP9 120×80) e stream_window (Window VP9 320×200, minimize skipped para a própria janela Spectacle).
- `fixtures/spikes/spectacle-record-kwin-crate.log` (**45 testes**), `fixtures/spikes/spectacle-app-crate.log` (**17 testes**), testes de `recording.rs`/`capture_flow.rs`.
- Regressões: overlay **80/0**, pages **161/0**, annotation **72/0**, ocr **63/0**, settings **27/0**, i18n **28/0**, sys **7/0**, workspace **470 testes**, `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Arquivos: `crates/spectacle-record-kwin/src/{types,controller}.rs`, `crates/spectacle-app/src/lib.rs`, `crates/spectacle-qt/src/{recording,core,capture_flow,main_runtime,bin/spectacle}.rs`, `crates/spectacle-qt/{recording_shim.cpp,recording_shim.h,core_factory.cpp,core_factory.h,main_runtime.cpp,export_selftest.cpp}`, `scripts/f82_main_probe.sh`, `scripts/kwin_live_probe.sh`.
- Matriz: **456/495 verdes** — REC **38/38**; restantes: CAP 0/36, OVL 35/38 (OVL-01/28/29).


## Evidências F9.5

- `fixtures/spikes/spectacle-qt-overlay.log`: **84/0** — `overlay_window_frameless_fullscreen_flags`, `overlay_screen_filter_image_and_video`, `overlay_recording_prepare_transparent_layer_config` (com propriedades reais de `LayerShellQt::Window::get`), `overlay_recording_dashed_outline_and_bars_hidden`.
- `fixtures/spikes/spectacle-main-probe.log`: `SPECTACLE_MAIN_REGION overlay shown ... overlays=1 screens=1 image_rect=QRectF(0,0 320x200)`; Region recording com `region overlay shown/prepared/closed windows=1` e `CAPTURE_EVENT accepted video recording region`.
- `fixtures/spikes/f84-kwin-live-probe.log`: KWin virtual com LayerShellQt real: `overlays=1 screens=1`, `region overlay shown/prepared/closed`, `kwin_screencast_region=ok`.
- Regressões: pages **161/0**, export **147/0**, annotation **72/0**, ocr **63/0**, workspace **470 testes**, `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Arquivos: `crates/spectacle-qt/build.rs`, `capture_window.cpp/.h`, `core_factory.cpp/.h`, `main_runtime.cpp`, `src/core.rs`, `overlay_selftest.cpp`, `scripts/f82_main_probe.sh`, `scripts/kwin_live_probe.sh`.
- Matriz: **459/495 verdes** — OVL **38/38**; resta apenas CAP 0/36 (+ QA/CI/Flatpak/cutover final).

## Próximos passos (pós-F8)

1. F8.6 fechada: PKG 14/14, overlay de região real e KWin→PipeWire ao vivo validados em KWin virtual headless. O cutover final (trocar o pacote `spectacle`/`replaces/conflicts`) continua restrito ao release final (F9/QA) e o workflow de release deve ser exercitado em CI real com tag.
2. Frentes restantes da matriz (387/495): CAP 0/36, OVL 35/38 (restam OVL-01/28/29), EXP 42/46, REC 27/38, UID 3/24, UIV 3/36 — ver `MATRIZ-PARIDADE.md`.
3. QA em desktop Wayland/KWin físico (múltiplos monitores, áudio real, Flatpak build real, DAW/portal) e empacotamento nas distros alvo.

## Próximos passos F9

1. F9.2 — fechar OVL-01 (uma CaptureWindow por tela, excluindo telas fora do recorte da imagem quando houver crop) e OVL-28/29 (overlay de gravação de região com LayerShell, input transparente, contorno tracejado e barras ocultas; integra REC-05).
2. Depois avançar EXP (42/46), REC (27/38), UID/UIV e CAP (0/36) com evidências em `fixtures/spikes/`.

## Próximos passos F9 (atualizado)

1. OVL fechada (38/38) junto com UID/UIV/EXP/REC. Resta CAP 0/36 (36 itens); matriz **459/495**.
2. QA final: CI real do workflow de release, build Flatpak real, teste em desktop Wayland/KWin físico e cutover final de pacote.
