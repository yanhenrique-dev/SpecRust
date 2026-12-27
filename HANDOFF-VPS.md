# HANDOFF — Continuar a migração do Spectacle (Rust) na VPS

> Documento para o agente que vai continuar este trabalho a partir da VPS.
> Leia inteiro antes de codar. Responda e documente em **pt-BR** (o usuário é brasileiro).
> Commits no estilo `feat(f3): ...`, `fix(...): ...` (escopo = fase), como no histórico.

## O que é este projeto

Migração do **KDE Spectacle 6.8.80** (C++/Qt, snapshot de referência em `spectacle-master/`, fora do repo)
para **Rust**, seguindo o **Trilha A** do plano:

- Toda a lógica em Rust (domínio, config, captura, seleção, modelos, exportação, gravação, OCR);
- Interface **QML/Kirigami preservada** via **CXX-Qt 0.10** + Qt 6 do sistema;
- Shims C++ mínimos apenas onde não há equivalente Rust (janelas, `QMenu`, factories de QObject, prelude);
- `KQuickImageEditor` continua biblioteca externa (não portar o motor de anotação);
- Sem `unsafe` nos crates puros (`#![forbid(unsafe_code)]`). O crate `spectacle-qt` permite
  `unsafe` somente na cola CXX-Qt/shims.

## Baixar e preparar o ambiente

```bash
git clone https://github.com/yanhenrique-dev/spectacle-rust.git
cd spectacle-rust

# Toolchain Rust (o workspace pede rust-version 1.100)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup component add rustfmt clippy

# Dependências do sistema (Debian/Ubuntu; ajuste os nomes de pacote à sua distro)
sudo apt update
sudo apt install -y qt6-base-dev qt6-declarative-dev qt6-tools-dev libgl1-mesa-dev
# Runtime QML necessário para os probes (Kirigami + KQuickImageEditor), se disponíveis:
#   qml6-module-org-kde-kirigami2, libkquickimageeditor0 / libkf6kirigami-dev etc.
# libkf6i18n-dev é OPCIONAL: se libKF6I18nQml existir, o build usa KLocalizedQmlContext
# real; senão, cai para um I18nContext mínimo automaticamente (com cargo:warning).
```

Se precisar comparar com o C++ original, baixe/extraia o snapshot do Spectacle 6.8.80 em
`../spectacle-master/` (irmão do repo) — os QMLs portados são cópias **verbatim** de `src/Gui/`.

## Verificar o estado (primeira coisa a rodar)

> **Atenção:** use um config limpo por probe (o `SelectionHarness` grava
> `selectionRect`/`rememberSelectionRect`); no Arch, gere o locale `pt_BR`
> (`localedef -i pt_BR -f UTF-8 pt_BR.UTF-8`) se necessário para o golden de Settings.

```bash
cargo fmt --all -- --check
cargo test --workspace                                   # esperado: 482 testes
cargo clippy --workspace --all-targets -- -D warnings

cargo build -p spectacle-qt --examples
cargo build -p spectacle-qt --bin spectacle
cargo build -p spectacle-cli --example cli_probe
cargo build -p spectacle-ipc --examples

# CLI pura (F7.1)
target/debug/examples/cli_probe                               # CLI_TEST_RESULT pass=20 fail=0

# D-Bus/instância única/ativação/KGlobalAccel/Unity (F7.2/F7.3; precisa de barramento de sessão)
dbus-run-session -- target/debug/examples/ipc_probe           # IPC_TEST_RESULT pass=18 fail=0
# Preferências completas (F7.4/F7.5)
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  SPECTACLE_CONFIG=$PWD/.tmp/vps-spectaclerc target/debug/examples/settings_probe # pass=27 fail=0

# Binário/main + D-Bus/instância única/QML/captura (F8.2/F8.3)
scripts/f82_main_probe.sh > /tmp/main-probe.log   # log de referência em fixtures/spikes/spectacle-main-probe.log
scripts/cap_probe.sh > /tmp/cap-probe.log          # CAP 36/36: log em fixtures/spikes/cap-probe.log
scripts/overlay_probe.sh > /tmp/overlay.log        # OVERLAY_TEST_RESULT pass=80 fail=0 (+ Ctrl+N/F1 no log)
scripts/dual_run_probe.sh > /tmp/dual-run.log      # log em fixtures/spikes/f84-dual-run.log
scripts/reproducible_build.sh > /tmp/repro.log     # PKG-01: binário+tarball reprodutíveis (lento: build limpo 2x)
scripts/package_probe.sh > /tmp/package.log        # PKG-02/06/08/14: install/uninstall, smoke QML, .deb, makepkg se disponível
scripts/release_probe.sh > /tmp/release.log        # PKG-10: SBOM/checksums/tarball/.deb + smoke offscreen/Xvfb
scripts/rollback_probe.sh > /tmp/rollback.log      # PKG-11: rollback C++ 6.8.4 + kreadconfig6
scripts/kwin_live_probe.sh > /tmp/kwin-live.log    # F8.6: KWin virtual headless: captura real + overlay + KWin→PipeWire
scripts/kwin_multioutput_probe.sh > /tmp/kwin-multi.log # F9.7: KWin virtual 2 saídas (640x200, subGeometryList, overlay 2 telas)
scripts/cutover_probe.sh > /tmp/cutover.log        # F9.7: cutover/rollback Arch real em container (pacman)
# Flatpak real (requer flatpak-builder + runtimes org.kde.Platform/Sdk//6.12 + rust-stable//26.08):
scripts/flatpak_probe.sh > /tmp/flatpak-probe.log  # F9.7: build offline, viewer/OCR, bundle .flatpak
python3 scripts/generate_sbom.py Cargo.lock /tmp/spectacle-sbom.cdx.json

# Probes QML offscreen (resultados esperados entre parênteses)
export SPECTACLE_CONFIG=$PWD/.tmp/vps-spectaclerc; mkdir -p .tmp
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  target/debug/examples/qt_bridge_probe SelectionHarness   # SELECTION_TEST_RESULT pass=32 fail=0
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  target/debug/examples/qt_bridge_probe GeometryHarness    # pass=33 fail=0
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  target/debug/examples/qt_bridge_probe ModelsHarness       # pass=44 fail=0
: > "$SPECTACLE_CONFIG"
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  SPECTACLE_CONFIG=$SPECTACLE_CONFIG target/debug/examples/overlay_probe   # pass=84 fail=0 (máscaras, alças, lupa, labels, barras/ações, atalhos, RTL, OVL-01/28/29; ver scripts/overlay_probe.sh)
: > "$SPECTACLE_CONFIG"
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  SPECTACLE_CONFIG=$SPECTACLE_CONFIG target/debug/examples/pages_probe     # pass=161 fail=0 (inclui menus/Options/Help/modos/contexto, player de vídeo, UID 24/24 e UIV 36/36)
  SPECTACLE_CONFIG=$SPECTACLE_CONFIG target/debug/examples/annotation_probe # pass=72 fail=0 (idem + crop_tool_help_hint_visible OVL-20)
  SPECTACLE_CONFIG=$SPECTACLE_CONFIG target/debug/examples/ocr_probe        # pass=63 fail=0 (Tesseract real + fake + submenu OCR + Preferencias/fluxo + acao KIO)
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  SPECTACLE_CONFIG=$SPECTACLE_CONFIG target/debug/examples/export_probe    # pass=150 fail=0 (+ CopyPath remoto, REC-05/08/10/16/17/26/38, CAP-33 escala/DPR)
scripts/i18n_probe.sh                                                     # compila 58 .mo + i18n_probe pt_BR: pass=28 fail=0 (+ defaults localizados EXP-20)
# Settings (golden precisa de pt_BR para os nomes de data do QLocale):
printf '[General]\nautoSaveImage=false\n[ImageSave]\nimageFilenameTemplate=Old_<yyyy>\n' > .tmp/settings.spectaclerc
LC_ALL=pt_BR.UTF-8 LANG=pt_BR.UTF-8 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
  SPECTACLE_CONFIG=$PWD/.tmp/settings.spectaclerc \
  target/debug/examples/qt_bridge_probe SettingsHarness    # preview golden da F1
```

## Estrutura do repo

| Caminho | O que é |
|---|---|
| `crates/spectacle-domain` | Tipos puros sem Qt/IO: enums, filename engine (34 placeholders), `geometry.rs` (porte de `Geometry.cpp`), `selection.rs` (motor puro de seleção) |
| `crates/spectacle-config` | `spectaclerc` compatível com KConfig (32 campos + 5 migrações `kconf_update`), escrita atômica 0600 |
| `crates/spectacle-capture` | Contratos de captura, `orchestration.rs` (modos/atraso/shutter), `composition.rs` (multi-monitor/DPR) |
| `crates/spectacle-capture-kwin` | Backend KWin ScreenShot3→ScreenShot2 (zbus) |
| `crates/spectacle-capture-xcb` | Backend X11 via x11rb (RandR/XFixes, cursor, sombra aprox., grab on-click) |
| `crates/spectacle-export` | Núcleo puro de exportação (formatos/nomes/workspace/`autoExportActions`) |
| `crates/spectacle-record` | Núcleo puro de gravação (estados/clock, modos, formatos/encoders/áudio, frame budget, tempo) |
| `crates/spectacle-ocr` | Núcleo puro de OCR (status/timeout, catálogo/fallback Tesseract, coordenador, inline messages/notificação) |
| `crates/spectacle-annotation` | Núcleo puro de anotação (sync debounce 400 ms, toolbar/opções, fontes/targets, zoom) |
| `crates/spectacle-record-kwin` | Backend de gravação KWin/Wayland (`queryWindowInfo` zbus, protocolo `zkde_screencast_unstable_v1` v3–v5, fila de start, mapeamento do recorder) |
| `crates/spectacle-qt` | Ponte CXX-Qt/QML: `Settings`, `Geometry`, `SelectionEditor`/`Selection`, modelos, `SpectacleCore`/`VideoPlatform`/`ImagePlatform`, menus `QMenu` (shim C++), `CaptureWindow` multi-tela/Diálogo/Viewer |
| `crates/spectacle-cli` | Núcleo puro da CLI: clap (23 opções + `-t` legado), help/version/author/license, `ActivationPlan` (`SpectacleCore::activate`) e overrides de plataforma |
| `crates/spectacle-ipc` | Núcleo puro D-Bus/instância única/atalhos/desktop/sistema: `org.kde.Spectacle` em `/` (9 métodos + `StartAgent` + 4 sinais, introspecção XML própria), `KDBusService`/`org.freedesktop.Application`, `EventQueue`, `ShortcutActions`/`KGlobalAccel` (zbus), Unity Launcher (`com.canonical.Unity.LauncherEntry.Update`) e parser dos assets de empacotamento |
| `crates/spectacle-app` | Início F8: `AppActor` puro consumindo `ActivationPlan`/`IpcEvent`/`ShortcutEffect` e emitindo `AppCommand` (captura/gravação/abrir/editar/quit) |
| `packaging/` | `.desktop.cmake` traduzido com 9 Desktop Actions, `spectacle.notifyrc` (5 eventos), `org.kde.spectacle.appdata.xml`, `locales/*.po` (58), `org.kde.spectacle.service` e `app-org.kde.spectacle.service.in` |

## Estado atual por fase

- **F0** (workspace, CI, ADRs 0001–0013, spikes): concluída, com pendências de baseline/E2E (ver `docs/F0-STATUS.md`).
- **F1** (filename, config, geometria, ponte Settings/QLocale): concluída (`docs/F1-STATUS.md`).
- **F2** (captura): implementada; **bloqueios de ambiente** — X11 E2E precisa de Xvfb/Xorg
  (sob XWayland `GetImage` = `BadMatch`) e ScreenShot3 E2E precisa de KWin ≥ 6.8.80-ish
  (o local só expõe ScreenShot2). A VPS headless **não** resolve esses dois (`docs/F2-STATUS.md`).
- **F3** (casca QML): em andamento e bem avançada — overlay/diálogo/viewer reais offscreen
  (Overlay 49/0, Pages 63/0, Models 39/0), modelos em Rust com fiação plataforma→modelos,
  menus `QMenu` reais (ações de opções ligadas a `Settings`; exportar/ajuda/preferências ainda só logam),
  i18n KF6 condicional, `CaptureWindow` multi-tela (engine QML compartilhado, `allExposed`→`reset`,
  sync de visibilidade/títulos, `xdg_toplevel` via KWaylandExtras, `screenRemoved`), `[ViewerWindow]`
  compatível com `KWindowConfig` (`"<L>x<A> screen: Width/Height"`).
  Matriz de paridade: **21/495 verdes** (muitos itens `[~]` parciais). Ver `docs/F3-STATUS.md` (limitações numeradas) e `MATRIZ-PARIDADE.md`.
- **F4** (exportação): núcleo puro `spectacle-export` (37 testes) + ponte Qt real (`export_shim`/`ExportManager`: QImageWriter/scale, QFileDialog, KSystemClipboard assíncrono, Save/SaveAs/CopyImage/CopyPath, KIO remoto List/Mkpath/FileCopy, KRecentDocument, abrir pasta padrão, PostScreenshotCopyLocation, KNotification background/DBus com variantes Pictures/Screenshots/Vídeos/Screencasts/CopyPath e recordingSaved, QEventLoopLocker/250 ms/noNotify, quitAfterSaveCopyExport, impressão QPrinter/QPrintDialog/pdf/preview, abrir em apps via KService/ApplicationLauncherJob e Other Application via KOpenWithDialog offscreen, Purpose Share, DnD imagem/vídeo, QR via PrisonScanner, bridge autoExportActions, notificador `recordingSaved` via ExportManager, mensagens inline, slots do Viewer; probe `export_probe` 108/0). Falta Klipper real e fluxo F5/F8 — ver `docs/F4-STATUS.md`.
- **F5** (gravação): F5.1 `spectacle-record` (38 testes) + F5.2 `VideoFormatModel` QML (models probe 44/0) e `spectacle-record-kwin` (42 testes; probe `spectacle-record-kwin-probe.log` com zbus real e Wayland real contra Weston headless). F5.3: Recorder real KPipeWire (`recording_shim.cpp` + `src/recording.rs`), runtime integrado ao `VideoPlatform`/`SpectacleCore`/QML (estado/tempo, notificações `recordingStarted`/`recordingSaveInProgress`, bandeja SNI, `videoMode`/`currentVideo`, `RecordingSaved`→`exportVideo`) e `tempVideoUrl`/`exportVideo`. F5.4: Viewer/RecordingView em modo vídeo (player WebM/MP4 com seek/play/pause e GIF/WebP `AnimatedImage`), ações Copy Location/Save As de vídeo no `CaptureWindow` e `autoExportActions|Save`/notificação pelo modo no `recordingSaved`; `export_probe` 130/0, `pages_probe` 78/0. Falta validação ao vivo KWin→PipeWire, ícones animados da bandeja e parciais — ver `docs/F5-STATUS.md`. Matriz: **93/495 verdes** (REC 27/38, SYS 3/25).
- **F6** (OCR/anotação — concluída): F6.1 — crates puros `spectacle-ocr` (70 testes; catálogo/fallback/coordenador/menu + `selector::LanguageSelector`) e `spectacle-annotation` (33 testes); worker Tesseract real + `OcrCoordinator` no `SpectacleCore` (fallback `eng`→`afr` persistido, reconhecimento real, clipboard, inline messages, notificação `ocrTextExtracted`/temp file/keepalive, idioma avulso, timeout/erro/processing/sem screenshot/engine indisponível/vídeo, botão Extract Text), `AnnotationBridge` (debounce 400 ms + `logicalXY`, `syncExportImage`, nova captura, `cropCanvas`, toolbar/opções/undo/redo KQuickImageEditor reais). F6.2 — diálogos `showFontDialog`/`showColorDialog` (`QFontDialog`/`QColorDialog` não bloqueantes, alvos tool/Select/TextTool+TextOption, normalização Regular/Normal/Book/Roman, alpha preservado, rejeição/opção inválida e `commitChanges`) e menu Export > "Extract Text by Language" (submenu real no `menu_shim`, idiomas localizados sem `osd`, desabilitado em Processing, mensagens de indisponível/inicializando/sem dados, trigger via `startOcrExtractionWithLanguage`). F6.3 — fluxo OCR overlay/aceite automático (`SelectionEditor.acceptSelection` → `handleSelectionAccepted`: fecha capturas, `cropCanvas`, compõe `autoExportActions`, `adjust_actions_for_ocr_export`, viewer existente via `loadViewerExisting`, exporta; fluxo normal mantém viewer, `closeAfterOcr` pula Save/CopyPath/CopyImage, copia texto, notifica e fecha janelas) e Preferências → General → OCR em QML (`OcrPreferencesDialog.qml` + singleton Rust `OcrPreferences` + `spectacle_ocr::LanguageSelector`: checkboxes 1–4 com limite/desabilitação/quinto-último/default `eng`, Processing, Defaults/Apply/Cancel/OK, tooltips, estado indisponível, suspensão/retomada do sync OCR, persistência `closeAfterOcr`/`ocrLanguages` + sync do `Settings`). F6.4 — aceite de região não-OCR (`handleSelectionAccepted`: `cropCanvas`, `autoExportActions`/ações explícitas, `should_quit_after_export`, viewer `Unsaved*`; anotações no overlay compartilham o `AnnotationDocument`), `-E` via `editExistingImage`/`editExistingUrl` (viewer anotando com título do arquivo, validação de existência, nova captura limpa URL/estado), persistência `[Annotations]` entre sessões (`KConfig::setMainConfigName` para o `spectaclerc`, helpers `save/reload_config`, merge do grupo no `SettingsStore`, teste em processo novo `SPECTACLE_ANNOTATION_SESSION_CHECK`) e ativação da ação "Open in Text Editor" (OCR-17: temp `spectacle_ocr_<timestamp>.txt`, KIO URL/startup/delete temp; probe com fake text editor por não haver editor externo no offscreen). F6.5 — itens ANN restantes com eventos reais Qt6Test/QTest no viewer offscreen (`build.rs` módulo `Test`): Highlighter, Line/Arrow Shift 45°, Rectangle/Ellipse Shift/Ctrl, Pixelate/Blur Strength+undo, Number 1→2, TextTool inline (texto plano, Backspace/Home+Delete, Delete vazio remove item, commit 250 ms, cor/fonte/sombra, menu de contexto), CropTool (caixa/overlay 0.5/8 alças/resize/Enter/duplo clique/Esc/botão direito/undo-redo) + Crop→None no overlay fullscreen, Select 8 alças/hover/mover/resize + Delete/Backspace (`Keys.onPressed` em `AnnotationEditor.qml`), zoom fit/min/max/passos/SpinBox 25/Ctrl+wheel/Pinch, None+Flickable/scrollbars/roda e drag fora de anotação; `spectacle-config` 29 testes, `spectacle-export` 39 testes, `annotation_probe` 71/0 (3 execuções), `overlay_probe` 50/0, `ocr_probe` 63/0. **ANN 40/40 e OCR 28/28** — sem itens F6 restantes; F5/F7/F8 seguem. Matriz: **165/495 verdes** (ANN 40/40, OCR 28/28, SET 4/33, REC 27/38, SYS 3/25).
- **F7** (concluída): F7.1 — crate puro `spectacle-cli` (50 testes; `clap` builder com as 23 opções do snapshot + `-t/--transientonly` oculto com aviso de depreciação; `--help`/`--help-all` comparados ao oráculo C++ 6.8.4 normalizado, `--version` `2.0.0 (base Spectacle 6.8.80)`, `--author`/`--license` idênticos; erros `Unknown option`/`Missing value`/`Unexpected value` com exit 1; `ActivationPlan` com precedência Gui/Background/DBus, defaults por modo, captura/gravação/`-E`/`-R`/`-w`/delay/export actions e overrides `SPECTACLE_IMAGE_PLATFORM`/`SPECTACLE_VIDEO_PLATFORM`; `AboutData` com domínio/logo/licença) e `cli_probe` 20/0. F7.2 — crate puro `spectacle-ipc` (41 testes; `org.kde.Spectacle` em `/` com 9 métodos Q_NOREPLY + `StartAgent` e 4 sinais, introspecção XML idêntica ao oráculo C++ + StartAgent, `EventQueue`, `KDBusService::CommandLine` em `/MainApplication` com encaminhamento de argumentos/working dir/exit status e instância única sem roubo de nome, `--new-instance`, `org.freedesktop.Application` Activate/Open/ActivateAction para as 9 Desktop Actions, cliente `KGlobalAccel` com os 10 atalhos/defaults, `a(ai)` de 4 ints, flags 0/8 (`IsDefault`), rótulos dinâmicos Wayland/X11, sinais `pressed` e efeitos de `activateAction`; assets em `packaging/desktop` e `packaging/dbus`) e `ipc_probe` 18/0 sob `dbus-run-session` (log `fixtures/spikes/spectacle-ipc-probe.log`; oráculo KGlobalAccel em `fixtures/spikes/kglobalaccel-cpp-oracle.log`). F7.3 — `packaging/desktop/spectacle.notifyrc` (5 eventos + traduções pt_BR), parser/testes no `spectacle-ipc`, ações `Open`/`Annotate` da notificação `newScreenshotSaved` (`Annotate` → `--new-instance --edit-existing <arquivo>`; recording só `Open`; CopyImage sem ações) com `export_probe` 134/0, helpers Unity Launcher + sinal real `com.canonical.Unity.LauncherEntry.Update` (`ipc_probe` 18/0), notificação OCR já coberta; `AboutData` testado. F7.4 — `SettingsDialog.qml` completo (General/Image Saving/Video Saving/Shortcuts com OCR embutido, snapshot/Cancel/Apply/Defaults, auto-extensão de filename, placeholders clicáveis, formatos/qualidade, `ShortcutEditor`/QML `ShortcutsEditor` 10 ações) e fiação `showPreferencesDialog`/Options → Configure Spectacle…/Help → About; `settings_probe` 23/0 (`fixtures/spikes/spectacle-qt-settings-dialog.log`), `ocr_probe` 63/0 e `pages_probe` 78/0. F7.5 — SET **33/33** (topmost/altura limitada, Wayland sem Return focus, Browse/FolderDialog, headings nível 2), CFG **44/45** auditado com `spectacle-config` 29 testes, guarda Wayland/KWin em `spectacle-cli`; `settings_probe` 26/0. F7.6 — CFG **45/45**, 58 `.po` exportados (`scripts/export_locales.sh`, `msgfmt --check` 58/0), AppStream `org.kde.spectacle.appdata.xml` e auditoria MNU (`MNU-11`..`16`, `19`..`23` verdes). F7.7 — OptionsMenu completo (tooltips, delay `QDoubleSpinBox` 0–999/1 casa/passo 1/"No Delay" sincronizado com Settings, checkable mantém menu aberto, submenu Help) e HelpMenu completo (Handbook, What's This?, Report Bug…, Switch Application Language…, About Spectacle/KDE com parent transiente e topmost); `pages_probe` **98/0**, `settings_probe` **26/0**. F7.8 — MNU-01 (popup ancorado X11/offscreen/Wayland anchor props/overflow/close outside), MNU-09/10 (menus de modos com atalhos globais + captura via fila QML e gravação runtime), MNU-24 (diálogo de erro GUI/D-Bus e stderr em background), MNU-25 (tooltips QML auditados) e MNU-26 (menu de contexto de texto com ações/clipboard/readOnly); `pages_probe` **113/0**, `export_probe` **138/0**; MNU **26/26**. F7.9 — I18N **13/13**: runtime KI18n/`SPECTACLE_LOCALE_DIR`, 58 `.mo` compilados/carregáveis, `pt_BR`/`en` completos (0 não traduzidos), menus/Rust/C++/QML/notificações/erros/títulos/atalhos, plurais/contextos, locale de números/datas, RTL, acessibilidade, tema/fallback Breeze, `NativeTextRendering` e troca de idioma em runtime; `i18n_probe` **27/0**. F7.10 — SYS-15 (animação de atraso + 16 progressos e 19 sinais Unity Launcher `com.canonical.Unity.LauncherEntry.Update` no `main_probe` com `-d 300`) e SYS-22 (keepalive `KeepaliveCounters`/`should_exit` no `AppActor` + loop do main honrando notificações/gravação/OCR; `SPECTACLE_MAIN_KEEPALIVE`/`keepalive=recording`); `spectacle-app` **16 testes**. F7.11 — SYS **25/25**: sessão sem restauração (`RestartNever` em `commitDataRequest`/`saveStateRequest`), `XDG_ACTIVATION_TOKEN` lido/aplicado ao mostrar/limpo, fallback `breeze` + caminhos de ícones, categoria de log `spectacle` (`SPECTACLE_LOG` debug/off), `QApplication::windowIcon()` nulo (logo só no `AboutData`); `sys_probe` **7/0**. Workspace **457 testes**. Matriz: **367/495 verdes** (PKG **14/14**, SET **33/33**, CFG **45/45**, MNU **26/26**, I18N **13/13**, SYS **25/25**, DB **21/21**, CLI **32/32**, ANN 40/40, OCR 28/28, REC 27/38). PKG parciais e F8.6 fechados (ver F8).
- **F8** (concluída; cutover final de release fica para F9/QA): F8.1 `spectacle-app` (16 testes, `AppActor`/keepalive/Unity); F8.2/F8.3 binário/main `spectacle` com QML real, D-Bus/instância única, captura KWin/fake→viewer/export, gravação fake/real; F8.4 instalador/tarball/cutover-rollback; F8.5 release assets/SBOM/dual-run; F8.6 — build reproduzível (`f84-reproducible-build.log`, binário e tarball `=1`, `docs/BUILD-REPRODUCIBLE.md`), `f84-package-probe.log` (83 arquivos, 58 locales, 10 licenças, QML instalado ok, `.deb` real, `makepkg_exit=0` com `.pkg.tar.zst` 225 entradas), `f84-release-probe.log` (SBOM 164, `SHA256SUMS`, offscreen+X11 Xvfb), `f84-rollback-probe.log` (C++ 6.8.4 intacto, `kreadconfig6` lê config Rust antes/depois, uninstall 0 arquivos), `f84-kwin-live-probe.log` (KWin 6.8.4 virtual headless: captura real ScreenShot2 PNG 320×200, overlay região 120×80, gravação KWin→PipeWire WebM VP9 320×200), `spectacle-main-probe.log` (overlay região real+auto-aceite), correções de tick de gravação/`ExportManager` sob demanda; **PKG 14/14**, matriz **367/495 após F8.6** (atual **495/495** com F9.1–F9.6), workspace **482 testes** (`docs/F8-STATUS.md`).
- **F9** (matriz concluída; QA físico/hardware pendente): F9.1 — OVL **35/38**: `overlay_probe` **80/0** (`scripts/overlay_probe.sh`; OVL-03/04/05/17/18/19/20/21/22/23/24/25/26/27/30/31/32/33/36/37; `annotation_probe` **72/0** com `crop_tool_help_hint_visible`), atalhos de janela em `CaptureWindow::keyPressEvent/keyReleaseEvent` (Escape/Preferences com fallback `Ctrl+Shift+,`/Ctrl+N/F1) e `objectName`s de teste no QML; restam OVL-01 (multi-tela/recorte), OVL-28/29 (overlay de gravação de região/LayerShell). F9.2 — EXP **46/46**: `LocalizedDefaults`/`apply_first_run_localized_defaults` persistidos uma vez (`spectacle-config` 32 testes, `i18n_probe` 28/0 com `first_run_localized_defaults_once_pt_BR`), `image_quality_formats_detected` (`settings_probe` 27/0), `copy_path_remote_url`/`export_video_copy_path_remote_url` (`export_probe` 140/0) e títulos `Unsaved*`→arquivo salvo (`annotation_probe` 72/0). F9.3 — UID **24/24** e UIV **36/36**: `pages_probe` **161/0** (DialogPage/ViewerPage: abas/Recording desabilitada, tooltips/Accessible, DelaySpinBox 0–99/2 casas, cancelamento do atraso, ações imagem/vídeo/OCR, menus ButtonMenu/down, zoom Ctrl+wheel/pinch/atalhos/clamp, drag/DnD e cursores, inline messages ancoradas, RTL, títulos Timer/Unsaved/Saved/Modified/Previous/default, atalhos Save/SaveAs/Copy/Print/Preferences/Ctrl+N/F1/Esc, resize, erro GUI com inline error), `spectacle-main-probe.log` com cancelamento real (`SPECTACLE_MAIN_DELAY canceled` + launcher stopped + sem arquivo), `launchAction=DoNotTakeScreenshot` e `SPECTACLE_ERROR_VIEWER shown=1 inline=1`; `CaptureWindow` separa registro de todas as janelas (`s_windows`) das janelas overlay (`s_captureWindows`); `TextContextMenuConnection` nos templates/atalhos/zoom/stroke/número; regressões overlay 80/0, annotation 72/0, ocr 63/0, export 140/0, settings 27/0, i18n 28/0, sys 7/0; workspace **463 testes**. F9.4 — REC **38/38**: overlay de gravação Region em modo vídeo (`RecordEvent::RegionRequested` → CaptureOverlay videoMode → `CAPTURE_EVENT accepted video recording region`), streams reais KWin validados no `f84-kwin-live-probe.log` (Screen VP9 320×200, Region VP9 120×80, Window VP9 320×200), minimização de janelas intersectantes (`RecordEvent::MinimizeWindows`, fullscreen escondido antes, `CaptureWindow` preservado), áudio filtrado por formato, `startRecordingWithOutput`/`-o` local + template em `Spectacle.XXXXXX`, bandeja SNI WebP started→pulse→static/fallback `media-record` com clique finalizando, locker de event loop/`AppActor::recording_finished`, `REC-31` (abas/menu desabilitados) e erro X11 “Screen recording is not available on X11.”; `export_probe` **147/0**, `spectacle-record-kwin` **45 testes**, `spectacle-app` **17 testes**, `fixtures/spikes/{spectacle-qt-export,spectacle-main-probe,f84-kwin-live-probe}.log`. F9.5 — OVL **38/38**: filtro de telas por interseção com a imagem/recorte (`OVL-01`), overlay de gravação transparente para input/always-on-top/LayerShell overlay (`OVL-28`, `libLayerShellQtInterface` linkada e propriedades reais testadas), contorno tracejado/barras ocultas/input transparente durante gravação (`OVL-29`), `show_region_overlay` multi-tela com prelude antes da imagem e Region recording mantendo overlay até `saved+exported` (`region overlay shown/prepared/closed`), validado também no KWin live (`kwin_screencast_region=ok`). Matriz **459/495** (OVL 38/38, UID 24/24, UIV 36/36, EXP 46/46, REC 38/38, CAP 0/36). F9.6 — CAP **36/36**, matriz **495/495**: `scripts/cap_probe.sh`/`fixtures/spikes/cap-probe.log` (KWin ScreenShot3/2 mock D-Bus 16/0 e 15/0 com métodos/options/fd/metadados/cancelamento/timeout 4 s/60 s; XCB E2E em Xvfb 11/0 com fixture A/B/C, frame EWMH, cursor XFixes, clip de transients com irmão na stacking order, sombra e cliques reais 5/5; seleção de plataforma/override/Null/guarda Wayland sob Weston; modos 63/3, 93/3, 77/1 aplicados ao QML e labels Wayland/X11; atraso com títulos 4/3/2/1 seconds, Unity Launcher 19 sinais, minimiza/hide ≤500 ms/restaura, cancelamento background/DBus/GUI viewer/GUI sem viewer; `-d 20` → 50 ms no XCB e 20 ms fora; metadados/DPR/subgeometrias propagados até PNG 160×100; erros D-Bus/background/GUI inline), KWin live ScreenShot2 com `CaptureScreen` por tela e `-f --scaled`, `export_probe` **150/0** (+3 CAP-33), workspace **482 testes**, fmt/clippy limpos;  F9.7 — QA/cutover fora da matriz: CI e release workflow reais no GitHub Actions em container Arch (Qt 6.12/KF6 + `lld`; CI `52053792457`/`52058251515`/`52061301742`/`52068280737`, release dispatch `52061310559` e release oficial por tag `v2.0.0` no run `52068283609` com fmt/clippy/test, build reproduzível, tarball/.deb/SBOM, release/package/KWin live/multi-output/CAP probes, artefato e GitHub Release `https://github.com/yanhenrique-dev/spectacle-rust/releases/tag/v2.0.0` com 9 assets baixados/verificados — inclui pacote Arch `spectacle-rs-2_2.0.0-1-x86_64.pkg.tar.zst` e bundle Flatpak; `f9-release-published.log`); Flatpak real completo (`org.kde.Platform/Sdk//6.12` + `rust-stable//26.08` + `cargo-sources.json` offline + kColorPicker/KPipeWire/layer-shell-qt/kquickimageeditor/leptonica/tesseract; `flatpak_probe=ok`, sem stubs, viewer QML + OCR 10 idiomas ativo eng, bundle 97.891.648 bytes); KWin virtual 2 saídas (`f9-kwin-multioutput.log`, `screens=2`, 640×200 com `sub_geometries=0,0,320,200,1;320,0,320,200,1`, `--scaled`, overlay 2 telas e crop 120×80, shutdown limpo); cutover/rollback Arch real (`packaging/arch/PKGBUILD` epoch 2 + provides/conflicts/replaces spectacle, `scripts/cutover_probe.sh` em container pacman: C++ 1:6.8.4-1 → spectacle-rs 2:2.0.0-1 → rollback C++ com SHA/versão/config preservados; `f9-cutover-probe.log`); restam apenas QA em hardware físico Wayland/X11 multi-monitor/DPR fraccionário/áudio e ScreenShot3 E2E.

## Convenções importantes (aprendidas na prática)

- CXX-Qt 0.10: propriedades camelCase geram campos camelCase e setters `set_<Prop>`;
  invokáveis não podem colidir com setters gerados; sobrecargas QML usam o mesmo `#[cxx_name]`
  com nomes Rust distintos; estado mutável extra via `RefCell` ou `rust_mut()`.
- `QApplication` é **obrigatório** para `QMenu`/Widgets: os exemplos usam o shim
  `spectacle_qt_create_application()` (o cxx-qt-lib não expõe `QApplication`). Não volte para `QGuiApplication` nos probes que abrem menus.
- Singleton QML `ImagePlatform`/`VideoPlatform` expõe enums com **bit flags reais** do C++
  (valores 1/2/4/8…), não sequenciais.
- Delegates de `Repeater` são `childItems`, não filhos `QObject` — helpers de teste devem percorrer as duas árvores.
- Rodar probes QML com `LC_ALL=C` (exceto o golden de `Settings`, que precisa de pt_BR)
  e `SPECTACLE_CONFIG` apontando para um arquivo temporário vazio, para não tocar no `spectaclerc` real do usuário.
  Recrie o arquivo antes de overlay/pages: o `SelectionHarness` persiste `selectionRect`/`rememberSelectionRect`.
- `CaptureWindow` usa um `QQmlEngine` compartilhado (`sharedQmlEngine()`) e um único prelude/`AnnotationDocument`;
  não crie outro engine por janela (os singletons `Settings`/`SelectionEditor`/`SpectacleCore` precisam ser os mesmos).
- `[ViewerWindow]` usa as chaves do `KWindowConfig` (`"<L>x<A> screen: Width/Height"`), não `Width`/`Height` puros;
  a leitura aceita fallback, mas a escrita deve manter o formato compatível com o C++.
- zbus: `RequestNameFlags` default inclui `AllowReplacement | ReplaceExisting | DoNotQueue`;
  para instância única use `.allow_name_replacements(false).replace_existing_names(false)` no
  `Builder` e `request_name_with_flags(..., DoNotQueue)` no alias público, senão a segunda
  instância rouba o nome. `KGlobalAccel` usa actionId com componente *friendly* `spectacle`
  (applicationName) e `a(ai)` de 4 ints; `setGlobalShortcut` envia `setShortcutKeys` flags 0 e 8.
- Ao terminar cada frente: atualizar `docs/Fn-STATUS.md`, a `MATRIZ-PARIDADE.md` (só marcar `[x]` com teste + evidência em `fixtures/spikes/`), o `README.md`, e commitar.

## Próximos passos (em ordem)

1. **Validar o clone**: build + testes + probes acima; corrigir o que quebrar no ambiente novo.
2. **Fechar a F3**: snapshots visuais do overlay comparados ao C++ 6.8.80, exclusão de telas fora do
   recorte da imagem real (F4), atalhos de janela Esc/Close/Quit/Ctrl+N/Help e restante de acessibilidade/RTL.
   (Multi-tela, `[ViewerWindow]` e fiação dos modelos já estão na F3.5 — ver `docs/F3-STATUS.md`.)
3. **F4 exportação** → **F5 gravação** → **F6 OCR/anotação (concluída)** → **F7 integrações/i18n/acessibilidade (concluída)** → **F8 paridade/cutover (concluída em F8.6)**
   (detalhes em `PLANO-MIGRACAO-RUST.md`, seção da fase correspondente).
4. Trabalhar sempre com evidência: testes verdes + log de probe salvo em `fixtures/spikes/`.
