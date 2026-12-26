# F7 — Status (início): integrações KDE, Preferências, CLI, i18n e acessibilidade

- **Data:** 2026-12-26
- **Escopo iniciado:** F7.1 — núcleo puro da CLI em `crates/spectacle-cli` (`#![forbid(unsafe_code)]`), com `clap` 4.6.10 (builder API), portando `CommandLineOptions.h/.cpp`, `Main.cpp` (`KAboutData`/`QCommandLineParser`), `SpectacleCore::activate` (modos/defaults/precedência) e `PlatformLoader.cpp` (overrides de ambiente). A integração com o binário/main, D-Bus, atalhos, Preferências completas, i18n e acessibilidade continua nos próximos blocos da F7/F8.
- **Situação (F7.1):** todos os 32 itens `CLI-01`..`CLI-32` verdes. O parser aceita as 23 opções do snapshot 6.8.80 com os mesmos nomes curtos/longos/argumentos e ordem, mais os padrões do KAboutData (`-h/--help`, `--help-all`, `-v/--version`, `--author`, `--license`, `--desktopfile <file name>`), e o alias legado `-t/--transientonly` do 6.8.4 oculto na ajuda com aviso de depreciação (ADR-0012). A resolução (`resolve`) reproduz `SpectacleCore::activate`: precedência Gui/Background/DBus (`-g`, `-l`, `-E` forçam GUI; Background vence DBus), defaults por modo (Background ignora `captureOnClick`/ponteiro/decoração/sombra das settings; GUI/DBus combinam settings + flags), `onClick` gateado por `ShutterModes::ON_CLICK` (KWin só Immediate vs XCB BOTH), delay (`-1` com on-click, parse inválido → 0), modos de captura (`-f`, `--scaled`, `-m`, `-a`, `-r`, `-u`/`-t` com `resolve_grab_mode`), gravação (`-R r/s/w` case-insensitive; inválido → aviso + `ActionKind::Quit`), `-E` existente → `ActionKind::EditExisting` (ausente ignora e segue fluxo GUI), `-l`/`launchAction=DoNotTakeScreenshot` sem modo CLI → `OpenDialog`, `-s` → `DbusOnly`, `-d`/`-o`/`-c`/`-C`/`-n`/`-i`/`-p`/`-e`/`-S`/`-k`/`--desktopfile` propagados, `export_actions` integrado ao `spectacle-export::auto_export_actions` e `--help`/`--help-all`/`--version`/`--author`/`--license` idênticos ao oráculo C++ 6.8.4 em inglês (com `--version` deixando claro `2.0.0` e base `6.8.80`). Os overrides `SPECTACLE_IMAGE_PLATFORM`/`SPECTACLE_VIDEO_PLATFORM` seguem os nomes de classe do `PlatformLoader` com fallback e avisos de valor inválido. Falta na F7: D-Bus/instância única/desktop actions, atalhos globais, notificações/bandeja completas, menus restantes, páginas de Preferências, i18n e acessibilidade.
- **Situação (F7.2):** D-Bus/instância única/desktop actions/atalhos globais completos no crate puro `spectacle-ipc` (`#![forbid(unsafe_code)]`, `zbus = "=5.19.0"`). **DB 21/21** e **SYS-01..06 + SYS-25** verdes: serviço `org.kde.Spectacle` em `/` com os 9 métodos do adaptador (Q_NOREPLY, `int` -1/0/1) + `StartAgent` (ADR-0013) e 4 sinais; introspecção XML idêntica ao oráculo C++ (arg names camelCase, anotações NoReply) + StartAgent; `EventQueue` FIFO para o AppActor; `KDBusService` (`CommandLine` em `/MainApplication`) com instância única sem roubo de nome e encaminhamento de argumentos/working dir/exit status; `--new-instance` independente; `org.freedesktop.Application` (`Activate`/`Open`/`ActivateAction`) para D-Bus activation e as 9 Desktop Actions; cliente `KGlobalAccel` com catálogo `ShortcutActions` (10 ações, defaults, rótulos dinâmicos Wayland/X11), registro/leitura via D-Bus, sinais `pressed` e efeitos de `activateAction` (inclusive toggle de gravação); assets de empacotamento `.desktop.cmake` (traduzido, 9 ações), service file D-Bus e unit systemd. Restam na F7: notificações/bandeja completas, telas de Preferências (SET-29/30), menus restantes, i18n/AppStream/acessibilidade e títulos/tema/janelas.
- **Situação (F7.3):** integrações de sistema restantes em `spectacle-ipc`/`spectacle-qt`/`spectacle-cli`: `spectacle.notifyrc` empacotado e validado por parser/testes (5 eventos, nomes/comentários, `Action=Popup`, traduções pt_BR); `newScreenshotSaved` ganhou as ações `Open` e `Annotate` (somente screenshot com arquivo; `Annotate` monta `--new-instance --edit-existing <arquivo>` com seam fake de processo e `Open` invoca a URL salva; `recordingSaved` só tem `Open`; CopyImage sem ações); `AboutData` completo (componente/display/versão/descrição/autores/domínio `kde.org`/logo `spectacle`/licença GPL v2); helpers Unity Launcher (`progress-visible`/`progress`) e emissão real do sinal `com.canonical.Unity.LauncherEntry.Update`; notificação `ocrTextExtracted`/`Open in Text Editor` já coberta na F6. `SYS-07`, `SYS-11`..`SYS-14`, `SYS-18` verdes; `SYS-15` parcial (helper/sinal testados, animação de atraso no AppActor fica para F8). Restam na F7: Preferências completas (SET), menus/Help restantes (MNU), i18n/AppStream/acessibilidade e títulos/tema/janelas.
- **Situação (F7.4):** `SettingsDialog.qml` completo com 4 páginas (General, Image Saving, Video Saving, Shortcuts), botões OK/Cancel/Apply/Reset/Help e fiação real em `CaptureWindow::showPreferencesDialog()`/Options → Configure Spectacle…/Help → About. `Settings` singleton ganhou `launchAction`, `printKeyRunningAction`, local/qualidade/formato/template de imagem e vídeo, previews com extensão, detecção automática de extensão no template, lista de placeholders e suporte a formatos/qualidade. Shortcuts usa o modelo puro `spectacle_ipc::ShortcutEditor` + singleton QML `ShortcutsEditor` (10 ações, edição, Defaults, Apply/Cancel — SET-29/30). OCR continua na página General com os mesmos objectNames (probe OCR 63/0). **SET 28/33** verdes; parciais: `SET-08` (combo de 3 opções, falta ocultar Return focus em Wayland), `SET-16`/`SET-24` (TextField em vez de KUrlRequester com navegador), `SET-31` (títulos em negrito, sem níveis KTitleWidget); `SET-03` (topmost/limite de tela) pendente; `MNU-08`/`MNU-17` parciais. Restam na F7: completar SET-03/08/16/24/31 e MNU restantes, i18n/AppStream/acessibilidade e títulos/tema/janelas.
- **Situação (F7.5):** fechamento da **SET 33/33** e auditoria da configuração **CFG 44/45**: `SettingsDialog` ganhou topmost herdado da janela ativa + altura limitada à tela (`SET-03`), remoção de “Return focus to Spectacle” em sessão Wayland (`SET-08`), botões Browse com `FolderDialog` nos campos de localização (`SET-16`/`SET-24`) e títulos `Kirigami.Heading` nível 2 (`SET-31`). `spectacle-cli::platform::wayland_kwin_guard` implementa a mensagem/comportamento exatos do `Main.cpp` para Wayland sem KWin (`SYS-20`). Itens CFG-01..44 marcados com evidência dos 29 testes de `spectacle-config` (32 campos/defaults, XDG, 5 migrações, preservação de chaves desconhecidas, escrita atômica 0600, arquivo ausente/inválido); `CFG-45` fica `[~]` (ordem/IDs de `spectacle.upd` cobertos; metadados `update_info` não parseados). Restam na F7: menus restantes (MNU), i18n/AppStream/acessibilidade e títulos/tema/janelas.
- **Situação (F7.6):** **CFG 45/45** (teste de preservação de `update_info` no `SettingsStore`), **58 catálogos `.po`** em `packaging/locales` gerados por `scripts/export_locales.sh` (57 locales do sistema 6.8.4 + `en.po`; fallback de cabeçalho para `ga`; todos `msgfmt --check` ok) e `packaging/desktop/org.kde.spectacle.appdata.xml` (AppStream com resumo/descrição pt_BR inline, licença, launchable, categorias, releases) + teste no `spectacle-ipc` (`SYS-24`/`I18N-06` verdes, `I18N-01` parcial: novos textos F6/F7 ainda não traduzidos/revisados). Auditoria **MNU** com evidências já existentes de `export_probe`/`annotation_probe`: `MNU-11`..`MNU-16` e `MNU-19`..`MNU-23` verdes (folder/print/OCR/share/apps/Other Application, Save As imagem/vídeo, print, QColorDialog/QFontDialog). Restam MNU-01..10/17/18/24/25/26, i18n-02..05/07..13 e acessibilidade/tema/títulos; F8 ainda não iniciada.

## Arquivos (F7.1)

- `crates/spectacle-cli/Cargo.toml` — crate puro dependendo de `clap` 4.6.10 (`default-features = false`, features `std` + `error-context`), `spectacle-config`, `spectacle-capture`, `spectacle-domain` e `spectacle-export`.
- `src/options.rs` — `OptionId` (23 opções na ordem de `CommandLineOptions::allOptions`, `short`/`long`/`value_name`), `Cli` (campos tipados + `desktop_file`), `is_set`, `has_any_option`, `desktop_file_name` (default `org.kde.spectacle`), metadados de ajuda (`STANDARD_HELP_OPTIONS`, `SNAPSHOT_HELP_OPTIONS`, `TRANSIENT_ONLY_HELP_OPTION` oculto).
- `src/help.rs` — renderização da ajuda no formato do `QCommandLineParser` (coluna de descrição 42, quebra em 80 colunas com largura 37 na primeira linha e 38 nas continuações, opções padrão primeiro e depois as 23 opções, `--help-all` com o bloco de opções genéricas do Qt); `AboutData`, `version_text` (`spectacle 2.0.0 (base Spectacle 6.8.80)`), `author_text` (idêntico ao oráculo) e `license_text` (GPL v2 embutido de `src/gpl-2.0.txt`).
- `src/parse.rs` — comando `clap` com todas as opções + `-t/--transientonly` oculto; `parse_argv` retorna `Invocation { bin, action }` com `ParsedAction::{Help,HelpAll,Version,Author,License,Run(Cli)}` (help tem precedência sobre execução; erros de parse continuam vencendo); mapeamento de erros do clap para o formato do `QCommandLineParser`: `<bin>: Unknown option '<nome>'.`, `<bin>: Missing value after '<opção>'.` (preservando `-R` vs `--record`), `<bin>: Unexpected value: <valor>`, código de saída 1.
- `src/resolve.rs` — `StartMode`, `ActionKind`, `ActivationPlan`, `resolve`/`resolve_with_paths` (porte de `SpectacleCore::activate`), `export_actions` (integração com `spectacle_export::auto_export_actions`).
- `src/platform.rs` — `ImagePlatform::{KWin,Xcb,Null}`, `VideoPlatform::{Wayland,Null}`, `select_image_platform`/`select_video_platform` (override por env → KWin → XCB se X11 real (`XDG_SESSION_TYPE != wayland`) → Null; vídeo Wayland/X11(aviso)/Null; env inválido → aviso + fallback automático).
- `examples/cli_probe.rs` — probe da F7.1 (20 checagens) com comparação exata da ajuda contra os fixtures do oráculo C++ (`fixtures/help/spectacle-installed-help-en.txt` e `spectacle-installed-help-all-en.txt`, removendo apenas o alias `-t`); também suporta `--print-help`, `--print-help-all`, `--print-version`, `--print-author`, `--print-license` para gerar os golden files em `fixtures/help/spectacle-cli-*`.
- `fixtures/help/spectacle-installed-help-en.txt`, `spectacle-installed-help-all-en.txt`, `spectacle-installed-version-en.txt`, `spectacle-installed-author-en.txt`, `spectacle-installed-license-en.txt` — saídas do binário C++ instalado (6.8.4, `LC_ALL=C`, offscreen) coletadas como oráculo para a CLI.

## Decisões e observações (F7.1)

- **`clap` + formato QCommandLineParser:** o parse usa clap (builder), mas a ajuda e os erros são renderizados/formatados pelo crate para manter paridade com o `QCommandLineParser` (o help do clap tem layout e opções diferentes). O `-t/--transientonly` fica oculto na ajuda (snapshot 6.8.80 não o lista), mas é aceito com aviso e resolve como `--windowundercursor` (ADR-0012).
- **`--version`:** segue o PLANO §5: o binário Rust não finge ser 6.8.80; imprime `spectacle 2.0.0 (base Spectacle 6.8.80)`.
- **`--desktopfile`:** é armazenado em `Cli.desktop_file` e aplicado em `AboutData::with_desktop_file` / `Cli::desktop_file_name()`; o registro efetivo no IPC/plataforma será consumido pelo main (F8) e pela frente D-Bus/instância única (DB-19/20).
- **Wiring de processo:** `ActivationPlan` é o contrato puro consumido pelo futuro main/AppActor (F8): `new_instance`, `release_capture`, `no_notify`, `output`, `copy_image`/`copy_path` etc. já saem resolvidos; o comportamento de processo correspondente a `--new-instance` sem registrar no D-Bus permanece no item `DB-18` (frente D-Bus/IPC), e o `forceReleaseCapture` já existe no motor de seleção (`SelectionEngine::set_force_release_capture`, testado em `spectacle-domain`).
- **Oráculo de ajuda:** o binário instalado é 6.8.4 (tem `-t` e opções genéricas do Qt); o snapshot 6.8.80 removeu `-t`, então o probe normaliza o oráculo removendo essa entrada (linha + continuações). As opções genéricas do `--help-all` (QML debugger/QPA etc.) são mantidas no texto para paridade de formato.

## Evidências F7.1

- `fixtures/spikes/spectacle-cli-crate.log`: `cargo test -p spectacle-cli` — **49 passed, 0 failed**.
- `fixtures/spikes/spectacle-cli-probe.log`: `cli_probe` — **20 PASS, 0 FAIL** (`help_matches_oracle_snapshot`, `help_all_matches_oracle_snapshot`, `version_clear_about_rust_version_and_base`, `author_matches_oracle`, `license_matches_oracle`, `all_short_boolean_options_parse`, `value_options_parse`, `combined_short_flags_and_attached_values`, `legacy_transientonly_alias_hidden_and_warns`, `parse_errors_match_qcommandlineparser_shape`, `start_mode_precedence`, `per_mode_defaults_and_shutter_capability`, `delay_parsing_and_onclick_invalidation`, `capture_modes_and_scaled_warning`, `under_cursor_backend_fallback_window_or_transient`, `record_modes_and_invalid_quit`, `gui_dialog_launchonly_edit_existing_and_dbus_actions`, `remaining_flags_and_export_actions`, `platform_env_overrides_and_fallbacks`).
- `fixtures/help/spectacle-cli-help-en.txt` (60 linhas), `spectacle-cli-help-all-en.txt` (82 linhas), `spectacle-cli-version.txt`, `spectacle-cli-author.txt` (5 linhas), `spectacle-cli-license.txt` (341 linhas) — golden outputs.
- Regressões: probes F6/F5/F4/F3 não alterados (`annotation_probe` 71/0, `overlay_probe` 50/0, `ocr_probe` 63/0, `export_probe` 130/0, `pages_probe` 78/0, Selection 32/0, Geometry 33/0, Models 44/0, Settings golden); **386 testes** no workspace; `cargo fmt --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **197/495 verdes** (CLI **32/32**, ANN 40/40, OCR 28/28, SET 4/33, REC 27/38, SYS 3/25).

## Itens da matriz cobertos na F7.1

- **Novos `[x]` — CLI (32):** `CLI-01`..`CLI-32` (23 opções + `-t` legado + help/help-all/version/author/license/desktopfile + precedência/defaults/erros + env de plataforma), com evidência no crate puro e no probe.

## F7.2 — D-Bus `org.kde.Spectacle`, instância única, desktop actions e atalhos globais

### Arquivos (F7.2)

- `crates/spectacle-ipc/Cargo.toml` — crate puro (`#![forbid(unsafe_code)]`) com `zbus = "=5.19.0"` (mesma versão de `spectacle-record-kwin`), `spectacle-config`, `spectacle-domain` e `thiserror`.
- `src/interface.rs` — `TriBool` (`-1` = setting, `0` = false, demais = true), `DbusCommand`/`ResolvedCommand` (resolução contra `Settings` igual ao `SpectacleDBusAdapter.cpp`), `SpectacleIface` (`#[zbus::interface(name = "org.kde.Spectacle")]` com os 9 métodos + `StartAgent` + 4 sinais) e `SpectacleObject`, wrapper que implementa `Interface` com introspecção XML própria (args camelCase e anotações `org.freedesktop.DBus.Method.NoReply`), delegando o dispatch ao `SpectacleIface` gerado; `spawn_tasks_for_methods=false` mantém a ordem da fila.
- `src/events.rs` — `EventQueue` FIFO thread-safe (`push`/`try_pop`/`wait_timeout`/`drain`) e `IpcEvent::{Command, Activation, OpenRequest, Action}` com `ActivationRequest`, `OpenRequest` e `ActionRequest`.
- `src/kdbus.rs` — interfaces `org.kde.KDBusService` (`CommandLine(as, s, a{sv}) -> i` em `/MainApplication`) e `org.freedesktop.Application` (`Activate`/`Open`/`ActivateAction`), além dos clientes de encaminhamento `forward_command_line`, `forward_activate`, `forward_open`, `forward_activate_action`.
- `src/service.rs` — `ServiceNames` (default único `org.kde.spectacle` + público `org.kde.Spectacle`), `UniqueOutcome::{Primary, Forwarded, Independent}`, `start_unique_service` (registro sem `AllowReplacement`/`ReplaceExisting`, alias público tolerante a `NameTaken` como `Main.cpp`, encaminhamento `CommandLine` na segunda instância, bypass `--new-instance`) e `ServiceHandle` com emissão dos 4 sinais.
- `src/shortcuts.rs` — catálogo `ShortcutActions` (10 ações na ordem do C++: nomes internos, rótulos, defaults, rótulo dinâmico de `WindowUnderCursorScreenShot`, mapa para Desktop Actions), `KeySequence` com encoding `QKeySequence` e wire `(ai)` de 4 ints, `effect_for_action_name`/`effect_for_action` (porte de `SpectacleCore::activateAction`, toggle de gravação), `KGlobalAccelClient` (`doRegister`, `setShortcutKeys` flags 0/8, `getComponent`, `shortcutKeys`, `defaultShortcutKeys`, `shortcutNames`, `invokeShortcut`, iterator de `pressed`) e `parse_pressed_signal`.
- `src/packaging.rs` — parser de key files/desktop entry/D-Bus service/systemd unit e testes de paridade com os assets e o fixture `fixtures/desktop/org.kde.spectacle.desktop.cmake`; helpers `desktop_action_cli_args`, `cli_args_for_action`, `materialize`.
- `src/lib.rs` — reexports públicos e `#![forbid(unsafe_code)]`.
- `examples/ipc_probe.rs` — probe F7.2 (17 checagens) sob `dbus-run-session --`: instância primária/nomes, introspecção via alias público, `/MainApplication`, 9 métodos + `StartAgent` com -1/0/1, resolução tri-state, 4 sinais, encaminhamento de segunda instância, `--new-instance`, FDO `Activate`/`ActivateAction` (9 ações + parâmetro `av`)/`Open`, e cliente `KGlobalAccel` contra serviço fake zbus (tráfego/ordem/flags/actionId/wire lidos do oráculo C++ KF6, leituras, rótulo Wayland e sinais `pressed`).
- `packaging/desktop/org.kde.spectacle.desktop.cmake` — cópia verbatim do fixture/oráculo 6.8.80 (traduções preservadas, 9 Desktop Actions, placeholder `${KDE_INSTALL_FULL_BINDIR}`).
- `packaging/dbus/org.kde.spectacle.service` e `packaging/dbus/app-org.kde.spectacle.service.in` — service file D-Bus (`Name=org.kde.spectacle`, `Exec=/usr/bin/spectacle --dbus`, `SystemdService=app-org.kde.spectacle.service`) e unit systemd (`ExecStart=@BINDIR@/spectacle --dbus`, `BusName=org.kde.Spectacle`, `KillMode=process`).
- `fixtures/spikes/spectacle-ipc-crate.log`, `fixtures/spikes/spectacle-ipc-probe.log`, `fixtures/spikes/kglobalaccel-cpp-oracle.log` — evidências.

### Decisões e observações (F7.2)

- **Introspecção fiel ao adaptador C++:** o `#[zbus::interface]` geraria args em snake_case e sem anotações; `SpectacleObject` escreve o fragmento XML idêntico ao `spectacle-installed-introspect.xml` (9 métodos, `NoReply`, camelCase) e acrescenta `StartAgent` sem anotação (ADR-0013). O probe compara o fragmento inteiro ao oráculo.
- **Flags de nome no zbus:** o default de `RequestNameFlags` do zbus inclui `AllowReplacement | ReplaceExisting | DoNotQueue`; no primeiro probe a segunda instância **roubava** o nome único (retornava `Primary`). Corrigido com `.allow_name_replacements(false).replace_existing_names(false)` no builder e `RequestNameFlags::DoNotQueue` para o alias público. A introspecção root do zbus aninha `<node name="MainApplication">` com as interfaces; é válida e o probe aceita tanto a forma aninhada quanto self-closing.
- **`StartAgent`:** equivalente a `OpenWithoutScreenshot` (`DbusCommand::StartAgent` resolve para `ResolvedCommand::OpenWithoutScreenshot`), incluído em `org.kde.Spectacle` e no XML de introspecção; a decisão está na ADR-0013.
- **`Q_NOREPLY` e `-1/0/1`:** os 4 sinais e os 9 métodos do adaptador têm os mesmos nomes/args; `-1` usa a setting correspondente (`includePointer`/`includeDecorations`/`includeShadow`/`videoIncludePointer`), `0`/`1` (ou qualquer não-zero) forçam false/true; `RectangularRegion` força `includeDecorations=false` e usa a setting de sombra. O probe chama os métodos e verifica corpo de resposta vazio e anotações NoReply.
- **KDBusService/FDO:** `CommandLine` retorna `0` e enfileira `ActivationRequest` (`arguments`, `working_directory`, `platform_data`); o processo duplicado recebe o exit status pelo retorno do método. `Activate`, `Open` e `ActivateAction` enfileiram `ActivationRequest`/`OpenRequest`/`ActionRequest`; `forward_activate_action` aceita `av` e todas as 9 Desktop Actions mapeiam para os efeitos de `activateAction`.
- **KGlobalAccel (diferenças capturadas do oráculo C++):** `actionId` tem 4 campos `[org.kde.spectacle.desktop, ação, spectacle, rótulo]` — o componente *friendly* é `spectacle` (applicationName), não `"Spectacle"`; as chaves viajam como `a(ai)` com 4 ints `[qt_int, 0, 0, 0]` (`[301989970,0,0,0]` para Meta+Shift+R); `setGlobalShortcut` com `isConfigurationAction=true` faz `doRegister` → `setShortcutKeys` flags **0** → `getComponent` → `setShortcutKeys` flags **8** (`IsDefault`). `effect_for_action_name` segue `SpectacleCore::activateAction` (gravação ativa → qualquer ação finaliza; `_launch` não tem branch, quem trata é o kglobalacceld via `X-KDE-Shortcuts`).
- **Rótulos do `.desktop` vs `ShortcutActions`:** a ação `OpenWithoutScreenshot` tem rótulo diferente no `.desktop` ("Launch without taking a screenshot") e no QAction ("Launch Spectacle without capturing"); os dois textos foram preservados e o teste documenta a diferença. `.desktop` usa o rótulo X11 de `WindowUnderCursorScreenShot` ("Capture Window Under Cursor").
- **Service/systemd:** o service D-Bus usa `X-DBUS-ServiceName=org.kde.Spectacle` no `.desktop` e `Name=org.kde.spectacle` no `.service` (como no arquivo instalado); o unit systemd instalado usa `BusName=org.kde.Spectacle` (maiúsculo), preservado no template.
- **Limitações/ambiente:** a VPS não tem `kglobalacceld` real; o cliente foi validado contra um serviço zbus fake com o tráfego medido do C++ KF6. O binário/main/AppActor que consome `EventQueue`/`ActivationPlan`, a UI de Preferências de atalhos (SET-29/30), i18n/AppStream (SYS-24 parcial) e o cutover ficam para F7.3/F8.

### Evidências F7.2

- `fixtures/spikes/spectacle-ipc-crate.log`: `cargo test -p spectacle-ipc` — **38 passed, 0 failed** após F7.3 (33 na F7.2 + 2 de `notifyrc` + 3 de `unity`).
- `fixtures/spikes/spectacle-ipc-probe.log`: `dbus-run-session -- target/debug/examples/ipc_probe` — **18 PASS, 0 FAIL** após F7.3 (17 da F7.2 + `unity_launcher_update_signals_match_cpp`; lista completa na F7.2/F7.3).
- `fixtures/spikes/kglobalaccel-cpp-oracle.log`: tráfego `dbus-monitor` do probe C++ KF6 (`KActionCollection` + `KGlobalAccel::setGlobalShortcut`) que fixou actionId, `a(ai)` de 4 ints e flags 0/8.
- Regressões: workspace **419 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos; `spectacle-cli` 49 testes e probe F7.1 sem alterações.
- `MATRIZ-PARIDADE.md`: **225/495 verdes** (DB **21/21**, CLI **32/32**, ANN 40/40, OCR 28/28, SYS 10/25, REC 27/38, SET 4/33).

## Itens da matriz cobertos na F7.2

- **Novos `[x]` — DB (21):** `DB-01`..`DB-21` (serviço/interface, 9 métodos, `StartAgent`, 4 sinais, instância única/encaminhamento, `activateActionRequested`, `--new-instance`, 9 Desktop Actions, `DBusActivatable`/service file, Q_NOREPLY + -1/0/1), com evidência no crate e no probe D-Bus real.
- **Novos `[x]` — SYS (7):** `SYS-01` (metadados do `.desktop`), `SYS-02` (10 atalhos/defaults), `SYS-03` (nomes internos = Desktop Actions), `SYS-04` (componente KGlobalAccel e registro/leitura via D-Bus), `SYS-05` (rótulos dinâmicos Wayland/X11), `SYS-06` (toggle de gravação por atalho), `SYS-25` (ações do app via D-Bus activation sem segunda instância).
- **Parcial:** `SYS-24` (`[~]`) — traduções do `.desktop` preservadas no asset e testadas (pt_BR); AppStream ainda não empacotado (F7.3).

## F7.3 — Integrações de sistema restantes (notifyrc, notificações, Unity Launcher, AboutData)

### Arquivos (F7.3)

- `packaging/desktop/spectacle.notifyrc` — cópia verbatim do fixture/oráculo (5 eventos: `newScreenshotSaved`, `recordingStarted`, `recordingSaveInProgress`, `recordingSaved`, `ocrTextExtracted`, com nomes/comentários/traduções e `Action=Popup`).
- `crates/spectacle-ipc/src/packaging.rs` — `NotifyRc`/`NotifyEvent`, `NOTIFY_EVENT_IDS`, `parse_notifyrc` e testes de paridade com o fixture e traduções pt_BR; `NOTIFYRC_FILE` embutido.
- `crates/spectacle-ipc/src/unity.rs` — `reset_properties`/`started_properties`/`progress_properties`/`stopped_properties`, `emit_unity_launcher_update` (sinal `com.canonical.Unity.LauncherEntry.Update` em `/org/kde/Spectacle` com desktop entry + `a{sv}`) e testes; probe D-Bus real em `examples/ipc_probe.rs`.
- `crates/spectacle-qt/export_shim.cpp/.h` — `newScreenshotSaved` registra ações `Open` e `Annotate` (screenshot com arquivo), `recordingSaved` apenas `Open`, CopyImage sem ações; no caminho live adiciona a ação `Annotate` lançando `--new-instance --edit-existing <arquivo>`; seams `spectacle_qt_export_last_notification_actions`, `set_fake_notification_actions`, `activate_last_notification_action`, `last_notification_action_invoked/url`, `last_annotate_program/args`.
- `crates/spectacle-qt/export_selftest.cpp` — 4 novas checagens (134/0 no total): ações e comando do `Annotate`, invocação do `Open`, recording só `Open`, CopyImage sem ações.
- `crates/spectacle-cli/src/help.rs` — `AboutData` ganhou `organization_domain` (`kde.org`), `program_logo` (`spectacle`) e `license_name` (`GPL v2`) + teste `about_data_matches_main_cpp_metadata` (50 testes no crate).
- `fixtures/spikes/spectacle-ipc-crate.log`, `spectacle-ipc-probe.log`, `spectacle-cli-crate.log`, `spectacle-qt-export.log` — evidências atualizadas.

### Decisões e observações (F7.3)

- **Notificação `newScreenshotSaved`:** o payload de texto/título/URLs já era testado desde a F4; agora as ações também são registradas e verificadas. `Annotate` usa o mesmo comando do C++ (`--new-instance` + `--edit-existing` + arquivo local); `Open` usa a URL salva. Sem daemon de notificações na VPS, a ativação foi exercitada com o seam fake (como no `ocr_probe`), e o caminho live mantém `KIO::OpenUrlJob` com `xdgActivationToken`.
- **`ocrTextExtracted`:** já implementado e provado em `fixtures/spikes/spectacle-qt-ocr.log` (evento, título "Text Extracted", ação "Open in Text Editor" com arquivo temp/startup id); `SYS-11` foi marcado com essa evidência.
- **Unity Launcher:** os helpers reproduzem as quatro atualizações do C++ (reset com `progress-visible=false`+`progress=0`, início `progress-visible=true`, valor `progress`, parada `progress-visible=false`); o sinal real foi observado no probe com `MessageIterator`/match rule. A animação de atraso em si ainda pertence ao AppActor/F8, por isso `SYS-15` fica `[~]`.
- **AboutData:** mantém a identidade Rust (`2.0.0`) com descrição "KDE Screenshot Utility", autores e endereço de bugs do oráculo, licença GPL v2, domínio `kde.org` e logo `spectacle` (README/Main.cpp).

### Evidências F7.3

- `fixtures/spikes/spectacle-ipc-crate.log`: **38 passed, 0 failed** (+5: `notifyrc_matches_fixture_and_has_five_events`, `notifyrc_keeps_pt_br_translations`, 3 de `unity`).
- `fixtures/spikes/spectacle-ipc-probe.log`: **18 PASS, 0 FAIL** (+`unity_launcher_update_signals_match_cpp`).
- `fixtures/spikes/spectacle-cli-crate.log`: **50 passed, 0 failed** (+`about_data_matches_main_cpp_metadata`).
- `fixtures/spikes/spectacle-qt-export.log`: **134 PASS, 0 FAIL** (+`notification_screenshot_actions_and_annotate_command`, `notification_open_action_invokes_saved_url`, `notification_recording_has_only_open_action`, `notification_copy_image_has_no_file_actions`).
- Workspace **425 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **231/495 verdes** (DB **21/21**, CLI **32/32**, ANN 40/40, OCR 28/28, SYS 16/25, REC 27/38, SET 4/33).

## Itens da matriz cobertos na F7.3

- **Novos `[x]` — SYS (6):** `SYS-07` (notificação `newScreenshotSaved` com ações Open/Annotate), `SYS-11` (notificação `ocrTextExtracted`), `SYS-12` (`spectacle.notifyrc` empacotado com 5 eventos/Popup), `SYS-13` (ação Open da notificação), `SYS-14` (ação Annotate `--new-instance -E`), `SYS-18` (AboutData).
- **Parcial:** `SYS-15` (`[~]`) — helpers Unity Launcher e sinal D-Bus testados; falta ligar a animação de atraso do AppActor (F8).

## F7.4 — SettingsDialog completo (General/Image/Video/Shortcuts) e fiação Options/Help

### Arquivos (F7.4)

- `crates/spectacle-ipc/src/shortcuts.rs` — `ShortcutEditor`/`ShortcutEditorEntry` (estado pending/saved/default, `set_keys`, `reset_all`, `reset_action`, `restore_defaults`, `commit`, `is_modified`/`is_default`, `saved_changes`), `parse_key_sequence_list`/`format_key_sequence_list` e `KeySequence::to_text`; 3 novos testes (41 no crate).
- `crates/spectacle-qt/src/shortcuts_editor.rs` — singleton QML `ShortcutsEditor` sobre o modelo puro (`actionCount`, `actionLabel`, `actionInternalName`, `keysText`, `savedKeysText`, `defaultKeysText`, `setKeysText`, `resetChanges`, `resetAction`, `restoreDefaults`, `applyChanges`, `hasChanges`, `isDefault`, revisão).
- `crates/spectacle-qt/src/settings.rs` — novas propriedades/invokables: `launchAction`, `printKeyRunningAction`, `imageSaveLocation`, `imageCompressionQuality`, `preferredImageFormat`, `imageSavePreview`, `videoSaveLocation`, `videoFilenameTemplate`, `videoSavePreview`, `imageFormatSupported`, `imageFormatSupportsQuality`, `imageFormatExtension`, `videoFormatExtension`, `filenamePlaceholders`, `defaultImageSaveLocation`/`defaultVideoSaveLocation`; auto-detecção de extensão em `writeImageFilenameTemplate`/`writeVideoFilenameTemplate`; `config.rs` com mapeamentos de `LaunchAction`/`PrintKeyRunningAction`.
- `crates/spectacle-qt/export_shim.cpp/.h` — `spectacle_qt_export_image_format_supported` e `spectacle_qt_export_image_format_supports_quality` (QImageWriter/QImageIOHandler).
- `qml/SettingsDialog.qml`, `GeneralOptionsPage.qml`, `ImageSaveOptionsPage.qml`, `VideoSaveOptionsPage.qml`, `ShortcutsOptionsPage.qml`, `PlaceholderTable.qml` — diálogo com lista de 4 páginas (ícones e nomes), botões OK/Cancel/Apply/Defaults/Help, snapshot/restauração no Cancel, Defaults por página, seção OCR na General com os mesmos objectNames da F6.3, previews, placeholders clicáveis com Show More/Show Fewer, formatos/qualidade e editor de 10 atalhos.
- `crates/spectacle-qt/capture_window.cpp` — `showPreferencesDialog()` agora carrega `SettingsDialog.qml` (via `spectacle_qt_show_preferences_dialog()`), diálogos About Spectacle/About KDE não bloqueantes e abertura do Handbook por URL em `spectacle_qt_show_help_action(int)`.
- `crates/spectacle-qt/src/menus.rs` — Options → Configure Spectacle… abre o SettingsDialog (fora de `with_store` para não reentrar no RefCell), Options → Help e HelpMenu chamam os diálogos reais.
- `crates/spectacle-qt/settings_selftest.cpp/.h`, `examples/settings_probe.rs` — probe offscreen com 23 checagens.
- `fixtures/spikes/spectacle-qt-settings-dialog.log`, `spectacle-ipc-crate.log`, `spectacle-qt-ocr.log`, `spectacle-qt-pages.log` — evidências atualizadas.

### Decisões e observações (F7.4)

- **Cancel/Apply/Defaults:** os setters do singleton `Settings` continuam gravando imediatamente no `SettingsStore` (padrão da ponte); o diálogo tira um snapshot ao abrir e `Cancel` restaura todos os campos via setters, `Apply` salva (`saveNow`) + commita atalhos + aplica OCR + atualiza snapshot, e `Defaults` restaura os padrões da página atual (OCR incluído na General). A compatibilidade com o probe OCR foi mantida usando o objectName raiz `ocrPreferencesDialog` e os objectNames `ocr*` nos botões/controles.
- **Atalhos (SET-29/30):** o editor é estado em memória sobre o catálogo `ShortcutActions` (10 ações, nomes internos/rótulos/defaults); a persistência real via `KGlobalAccel` D-Bus fica para o AppActor/F8 (o cliente já existe em `spectacle-ipc`). Textos inválidos são rejeitados e não sujam o estado; Cancel restaura os valores salvos.
- **Extensão no template:** a auto-detecção foi colocada nos setters Rust (`writeImageFilenameTemplate`/`writeVideoFilenameTemplate`) para ser testável por propriedade: `.png/.jpg/.jpeg/.jpe/.jfif/.webp/.avif/.jxl` e `.webm/.mp4/.webp/.gif` são removidas do template e trocam o formato preferido.
- **Fiação Options/Help:** chamar o SettingsDialog dentro de `config::with_store` causava panic `RefCell already borrowed`; a ação 10/11 saiu do closure. Os diálogos About usam `QMessageBox` com `open()`/`WA_DeleteOnClose` (não bloqueiam o probe offscreen). `MNU-08`/`MNU-17` ficam parciais (Help ainda sem submenu completo/What's This/Report Bug/Switch Language).

### Evidências F7.4

- `fixtures/spikes/spectacle-qt-settings-dialog.log`: `settings_probe` — **23 PASS, 0 FAIL** (`settings_dialog_opens`, `settings_singletons`, `settings_dialog_four_pages`, `settings_dialog_buttons`, `general_page_controls_and_ocr_section`, `general_changes_enable_apply`, `general_cancel_restores_snapshot`, `general_defaults_restore_page_values`, `general_apply_commits_and_keeps_dialog_open`, `image_page_controls_exist`, `image_quality_follows_format_capability`, `image_extension_autodetect_and_preview`, `image_placeholder_table_expand_and_insert`, `image_cancel_restores_format_and_template`, `video_page_format_extension_and_preview`, `video_cancel_restores_format_and_template`, `shortcuts_page_lists_ten_actions`, `shortcuts_edit_marks_modified_and_enables_apply`, `shortcuts_apply_commits_and_cancel_reverts`, `shortcuts_defaults_and_invalid_rejected`, `options_harness_load_for_wiring`, `options_preferences_action_opens_settings_dialog`, `help_menu_about_opens_dialog`).
- `fixtures/spikes/spectacle-ipc-crate.log`: **41 testes** (`ShortcutEditor`).
- `fixtures/spikes/spectacle-qt-ocr.log`: **63/0** (regressão OCR abrindo o novo SettingsDialog); `fixtures/spikes/spectacle-qt-pages.log`: **78/0**.
- Workspace **428 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos; sem `ReferenceError`/`TypeError` nos logs.
- `MATRIZ-PARIDADE.md`: **255/495 verdes** (SET **28/33**, DB 21/21, CLI 32/32, ANN 40/40, OCR 28/28, SYS 16/25, REC 27/38).

## Itens da matriz cobertos na F7.4

- **Novos `[x]` — SET (24):** `SET-01`, `SET-02`, `SET-05`..`SET-07`, `SET-09`..`SET-12`, `SET-17`..`SET-23`, `SET-25`..`SET-30`, `SET-32`, `SET-33` (diálogo 4 páginas + botões/Apply/Defaults/Cancel, General, Image Saving, Video Saving, Shortcuts 10 ações/Apply/Cancel, acesso por Options/atalho).
- **Parciais:** `SET-08` (combo 3 opções; falta remover Return focus em Wayland), `SET-16`/`SET-24` (TextField sem KUrlRequester/navegador), `SET-31` (títulos em negrito sem níveis KTitleWidget), `MNU-08` (Preferences real, Help ainda não é submenu), `MNU-17` (Handbook/About reais; faltam What's This/Report Bug/Switch Language).

## F7.5 — Fechamento das Preferências (SET 33/33), auditoria CFG e guarda Wayland/KWin

### Arquivos / mudanças (F7.5)

- `crates/spectacle-qt/capture_window.cpp` — `spectacle_qt_show_preferences_dialog()` herda `Qt::WindowStaysOnTopHint` da janela em foco/ativa e limita largura/altura à `availableGeometry` da tela.
- `crates/spectacle-qt/src/settings.rs` — invokável `isWaylandSession()` (`XDG_SESSION_TYPE=wayland` ou `WAYLAND_DISPLAY`).
- `qml/GeneralOptionsPage.qml` — combo de tecla de captura com 2 opções no Wayland (sem “Return focus to Spectacle”) e `Kirigami.Heading` nível 2 para “While Spectacle is running”/“Rectangular Region Selection”/“Text Recognition (OCR)”.
- `qml/ImageSaveOptionsPage.qml` / `VideoSaveOptionsPage.qml` — botões **Browse…** + `QtQuick.Dialogs.FolderDialog` para escolher a pasta de salvamento (`SET-16`/`SET-24`).
- `crates/spectacle-cli/src/platform.rs` — `WAYLAND_KWIN_REQUIRED_MESSAGE`, `WaylandKwinGuard`, `wayland_kwin_guard(is_wayland, kwin_available, background_or_dbus)` e teste `wayland_without_kwin_guard_matches_main_cpp` (`SYS-20`); exportado em `lib.rs`.
- `crates/spectacle-qt/settings_selftest.cpp` — +3 checagens: `settings_dialog_size_limited_to_screen`, `settings_dialog_topmost_follows_parent`, `general_wayland_hides_focus_window_option`, além da presença dos botões Browse e `level == 2` dos títulos.
- `fixtures/spikes/spectacle-qt-settings-dialog.log` (**26/0**), `spectacle-cli-crate.log` (**51 testes**), `spectacle-config-crate.log` (**29 testes**).

### Decisões e observações (F7.5)

- **Auditoria CFG:** os 45 itens de configuração já estavam implementados/testados desde F1/F3/F6 (`spectacle-config` 29 testes, `spectacle-qt` ViewerWindow/Annotation); a F7.5 apenas consolidou a evidência na matriz. `CFG-45` fica parcial porque o parser de `update_info` do `kconf_update` não existe (os IDs/ordem das 5 migrações são compatíveis com `spectacle.upd`).
- **Topmost do diálogo:** a janela de Preferências é criada sem parent; a flag é copiada de `QGuiApplication::focusWindow()`/`QApplication::activeWindow()` quando presente, e o tamanho é reduzido para caber na tela (testado offscreen com janela topmost).
- **Wayland sem KWin:** a guarda pura foi colocada em `spectacle-cli` (junto da seleção de plataforma) para ser consumida pelo main/AppActor na F8; em `--background`/`--dbus` retorna código 1, em GUI sinaliza `error_dialog` e continua. A mensagem é idêntica à do `Main.cpp`.
- **Limitações mantidas:** `MNU-08`/`MNU-17` continuam parciais (Help sem submenu completo/What's This/Report Bug/Switch Language); i18n/AppStream/acessibilidade/tema/títulos permanecem para o próximo bloco; `CFG-45` parcial.

### Evidências F7.5

- `fixtures/spikes/spectacle-qt-settings-dialog.log`: **26 PASS, 0 FAIL** (+3: tamanho limitado à tela, topmost herdado, Wayland oculta Return focus; presença de Browse e headings nível 2).
- `fixtures/spikes/spectacle-cli-crate.log`: **51 passed, 0 failed** (+`wayland_without_kwin_guard_matches_main_cpp`).
- `fixtures/spikes/spectacle-config-crate.log`: **29 passed, 0 failed**.
- Workspace **429 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **305/495 verdes** (SET **33/33**, CFG **44/45**, DB 21/21, CLI 32/32, ANN 40/40, OCR 28/28, SYS 17/25, REC 27/38).

## Itens da matriz cobertos na F7.5

- **SET restantes (5):** `SET-03` (topmost/altura limitada), `SET-08` (opções de tecla por plataforma), `SET-16` (local de imagem + Browse), `SET-24` (local de vídeo + Browse), `SET-31` (títulos com nível 2) — **SET 33/33**.
- **CFG (44):** `CFG-01`..`CFG-44` auditados com testes existentes; `CFG-45` `[~]`.
- **SYS (1):** `SYS-20` (guarda Wayland sem KWin com mensagem/comportamento exatos).

## F7.6 — CFG-45, catálogos `.po`, AppStream e auditoria MNU

### Arquivos / mudanças (F7.6)

- `crates/spectacle-config/src/settings.rs` — teste `update_info_metadata_is_preserved_across_store_save` (30 testes no crate; fecha `CFG-45`).
- `scripts/export_locales.sh` + `packaging/locales/*.po` — 58 catálogos: 57 locales a partir de `/usr/share/locale/*/LC_MESSAGES/spectacle.mo` (6.8.4) via `msgunfmt` e `en.po` (cabeçalho); `ga.po` recebe cabeçalho válido; todos passam `msgfmt --check`.
- `packaging/desktop/org.kde.spectacle.appdata.xml` — AppStream (`id`, `name`, `summary`/`description` em inglês e pt_BR inline, licença GPL-2.0-or-later, `launchable`, `binary`, categorias, keywords, URLs, developer, content_rating oars-1.1, releases 6.8.80/6.8.4).
- `crates/spectacle-ipc/src/packaging.rs` — `APPSTREAM_FILE` + teste `appstream_metadata_matches_desktop_and_packaging_contract` (42 testes no crate).
- `fixtures/spikes/spectacle-locales.log` — saída da exportação/validação dos locales.
- Auditoria MNU (sem mudança de código; evidências existentes de F4/F6 em `export_probe` e `annotation_probe`): `MNU-11`..`MNU-16`, `MNU-19`..`MNU-23` marcados com evidência.

### Evidências F7.6

- `fixtures/spikes/spectacle-locales.log`: `exported_locales=58`, `msgfmt --check` **58 ok / 0 bad**, `pt_BR.po` com `Text Extracted` → `Texto extraído`.
- `fixtures/spikes/spectacle-ipc-crate.log`: **42 passed**.
- `fixtures/spikes/spectacle-config-crate.log`: **30 passed**.
- Workspace **431 testes**; `cargo fmt --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **319/495 verdes** (CFG **45/45**, MNU 11/26, SYS 18/25, I18N 1/13, SET **33/33**, DB 21/21, CLI 32/32, ANN 40/40, OCR 28/28).

## Próximos passos F7

1. F7.7 — completar menus restantes (`MNU-01`..`10`, `17`, `18`, `24`..`26`), i18n/accessibilidade/tema/títulos (`I18N-02`..`05`, `07`..`13`) e SYS parciais.
2. F8 — binário/main e AppActor (`ActivationPlan`/`EventQueue`/guarda Wayland → captura/gravação/exportação reais, `allDone`, desktop actions, Unity launcher, atalhos KGlobalAccel), dual-run, empacotamento e cutover.

## F7.7 — OptionsMenu completo (delay/tooltips/submenu Help) e HelpMenu completo

### Arquivos / mudanças (F7.7)

- `crates/spectacle-qt/src/menus.rs` — `MenuEntry` com `tooltip`, `delay_entry(seconds, enabled)` (prefixo `\x01delay:`), `help_entries(prefix, kind_base)` (Handbook/What's This?/Report Bug…/Switch Application Language…/About Spectacle…/About KDE…), invocável `OptionsMenu.delayChanged(double)` (clamp 0–999, 1 casa, salva `captureDelay`) e sincronização dos checkboxes com o singleton QML `Settings` (`spectacle_qt_settings_sync_bool/double`); OptionsMenu vira submenu `Help` real; HelpMenu usa as 6 entradas completas (kinds 1..6).
- `crates/spectacle-qt/menu_shim.cpp/.h` — `\x01delay:` vira `QWidgetAction` com `QLabel("Delay:")` + `QDoubleSpinBox` (0–999, 1 casa, passo 1, `"No Delay"`, objectName `spectacleDelaySpinBox`, dispara `delayChanged(double)`); tooltips por ação (`QStringList tooltips`); ações checkable reabrem o menu via `popup` do owner (mantém menu aberto ao clicar/Enter/Espaço); `spectacle_qt_menu_anchor_window()` guarda a janela de origem do menu.
- `crates/spectacle-qt/capture_window.cpp` — `spectacle_qt_show_help_action(kind)` 1..6: Handbook (docs KDE), What's This? (`QWhatsThis::enterWhatsThisMode`), Report Bug… (bugs.kde.org), Switch Application Language… (`QDialog` com combo dos locales `.mo` disponíveis, aplica `QLocale::setDefault` e grava `kdeglobals`), About Spectacle… e About KDE… (`QMessageBox`); `presentHelpDialog` define parent transiente na janela de origem do menu, `WindowStaysOnTopHint` quando a janela está fullscreen/topmost, `requestActivate`/`raise`.
- `crates/spectacle-qt/core_factory.cpp/.h` — `spectacle_qt_settings_sync_bool` / `spectacle_qt_settings_sync_double` (setam a propriedade do singleton `Settings` para emitir `*Changed` e persistir via write do Rust).
- `crates/spectacle-qt/pages_selftest.cpp` — +20 checagens (98/0): tooltips das 7 opções, delay spinbox/label/Settings, checkable mantém aberto, delay desabilitado com Capture On Click e reabilitado, Configure + submenu Help, 6 ações do Help, diálogo About com parent transiente/topmost, diálogo Switch Language com combo/transiente, What's This? pelo submenu do Options.
- `crates/spectacle-qt/settings_selftest.cpp` — Help → About Spectacle… (rótulo com reticências) continua abrindo o diálogo (26/0).

### Evidências F7.7

- `fixtures/spikes/spectacle-qt-pages.log`: `PAGES_TEST_RESULT pass= 98 fail= 0` (menus Options/Help novos verdes; logs `OPTIONS_MENU_ACTION delay value=1.5`, `HELP_MENU_ACTION kind=5 dialog=about_spectacle`, `HELP_MENU_ACTION kind=4 dialog=switch_language languages= 58`, `HELP_MENU_ACTION kind=2 whats_this=1`).
- `fixtures/spikes/spectacle-qt-settings-dialog.log`: `SETTINGS_DIALOG_TEST_RESULT pass= 26 fail= 0`.
- Workspace **441 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **335/495 verdes** (MNU **20/26**: `MNU-02`..`MNU-08`, `MNU-17`, `MNU-18` novos).

### Decisões e observações (F7.7)

- **Protocolo do shim:** o prefixo de delay usa `\001delay:` (escape octal) — `"\x01delay:"` em C++ consome o `d` como dígito hexadecimal (`0x1d`), bug pego pelo teste de `menu_options_delay_spinbox`.
- **Persistência/sincronia:** os menus gravam direto no `SettingsStore` (`config::save`) e, quando o singleton QML `Settings` existe, setam a propriedade correspondente para emitir `captureDelayChanged`/`includePointerChanged` etc. (QML `DelaySpinBox` e páginas de Preferências refletem a mudança).
- **Help submenu:** no OptionsMenu, os itens do Help entram como `\x01subitem:` e kinds `21..26` (`HELP_KIND_BASE=20`), sem conflitar com os kinds 1..10 dos checkboxes/delay/Preferences.
- **Report Bug/Handbook:** abrem URLs oficiais via `QDesktopServices::openUrl` (logs `HELP_MENU_ACTION kind=1/3`); o probe offscreen valida presença das ações e os diálogos About/Switch Language/What's This sem disparar navegador externo.
- **Restantes F7:** `MNU-01` (base SpectacleMenu/Wayland anchor), `MNU-09`/`MNU-10` (menus de modos com atalhos globais), `MNU-24` (KMessageBox/stderr), `MNU-25` (tooltips QML), `MNU-26` (menu de contexto de texto — já implementado no shim/Rust, falta evidência dedicada), `I18N-02..05/07..13`, `SYS-15/22`.

## F7.8 — MNU restantes (popup, menus de modos, erros GUI/D-Bus/stderr, tooltips, contexto de texto)

### Arquivos / mudanças (F7.8)

- `crates/spectacle-qt/menu_shim.cpp/.h` — **MNU-01**: popup com parent transiente na janela âncora; no Wayland (ou `SPECTACLE_MENU_FORCE_WAYLAND=1` para probe) define `_q_waylandPopupAnchorRect` (rect do item em cena), `_q_waylandPopupAnchor` (`BottomEdge|LeftEdge`, RTL usa `RightEdge`), `_q_waylandPopupGravity` (`BottomEdge|RightEdge`) e `_q_waylandPopupConstraintAdjustment` (`slide_x|flip_y` = 9); no X11/offscreen calcula `mapToGlobal(0, altura)` e reposiciona para cima/esquerda se estourar a tela (corrigido o cálculo horizontal para `x - menuWidth + itemWidth`, como no `SpectacleMenu.cpp`). Também aceita `QStringList shortcuts` por entrada (`QAction::setShortcuts` com lista separada por `, `).
- `crates/spectacle-qt/src/shortcuts_bridge.rs` — atalhos atuais via `KGlobalAccelClient::read_current_shortcuts` com fallback para os defaults de `spectacle_ipc::SHORTCUT_ACTIONS` (sem sessão D-Bus/`SPECTACLE_SHORTCUTS_DEFAULTS_ONLY=1`); mapeia CaptureMode/RecordingMode → ação global.
- `crates/spectacle-qt/src/capture_mode_model.rs` — `CaptureModeItem.shortcuts` agora é `String` preenchido pelo catálogo (Rectangular Region `Meta+Shift+Print`, All Screens `Shift+Print`, Current Screen vazio, Active Window `Meta+Print`, Window Under Cursor `Meta+Ctrl+Print`).
- `crates/spectacle-qt/src/menus.rs` — **MNU-09/10**: `ScreenshotModeMenu`/`RecordingModeMenu` exibem os atalhos e disparam `core_take_new_screenshot`/`core_start_recording_mode` (Screenshot salva `captureMode` + sync QML Settings int + `Core.takeNewScreenshot` → fila `capture_flow`); `RecordingModeMenu` inicia gravação no `SpectacleCore` (tick imediato para refletir o estado).
- `crates/spectacle-qt/src/core.rs` + `capture_flow.rs` + `src/bin/spectacle.rs` — `takeNewScreenshot` enfileira o modo (`SCREENSHOT_CAPTURE_REQUEST`), o loop do binário drena `take_pending_capture()` e executa `perform_capture` (KWin/fake) com `resolve_grab_mode`; `SPECTACLE_MAIN_CAPTURE_ERROR` agora chama `show_error_message` e emite `ScreenshotFailed` no modo D-Bus.
- `crates/spectacle-qt/core_factory.cpp/.h`, `src/main_runtime.rs`, `src/export_manager.rs`, `src/core.rs` — **MNU-24**: `spectacle_qt_core_show_error_message(message, start_mode)` loga `qWarning` (`SPECTACLE_ERROR_MESSAGE`) sempre; em GUI(0)/D-Bus(2) abre `QMessageBox` crítico objectName `spectacleErrorMessageDialog` com parent transiente/topmost (`SPECTACLE_ERROR_DIALOG`); background(1) só stderr. `ExportManager::set_error` e falhas de gravação do Core roteiam por ele (inline message mantida só em GUI); main captura erro em background/D-Bus de forma equivalente.
- `crates/spectacle-qt/src/qml_tooltips.rs` — **MNU-25**: auditoria/teste dos tooltips QML (TtToolButton, CaptureSettingsColumn 5, RecordingSettingsColumn 3, CaptureModeButtonsColumn, RecordingModeMenuButton, GeneralOptionsPage OCR, AnnotationOptionsToolBarContents 6, ViewerPage Image Zoom) e do `TextContextMenuConnection` (right-click).
- `crates/spectacle-qt/pages_selftest.cpp` — +15 checagens (98→113): popup ancorado/overflow/close-outside/Wayland props, shortcuts e ação dos menus de captura/gravação (com fake recording), menu de contexto de texto (ações, estados com seleção, Copy via clipboard, Delete, readOnly).
- `crates/spectacle-qt/export_selftest.cpp` — +4 checagens (134→138): diálogo de erro em GUI, diálogo em D-Bus sem inline, background só stderr sem diálogo/inline, limpeza de diálogos.
- `crates/spectacle-qt/settings_selftest.cpp`/`main_runtime.cpp` — Help continua ok; main capture não duplica mais a captura via fila QML.

### Evidências F7.8

- `fixtures/spikes/spectacle-qt-pages.log`: **`PAGES_TEST_RESULT pass= 113 fail= 0`** (`menu_popup_anchor_position`, `menu_popup_overflow_repositions`, `menu_popup_closes_on_outside_click`, `menu_popup_wayland_props`, `menu_screenshot_mode_shortcuts`, `menu_screenshot_mode_trigger_saves_capture_mode`, `menu_recording_mode_shortcuts`, `menu_recording_fake_enabled`, `menu_recording_mode_trigger_starts_recording`, `text_context_editor_created`, `text_context_menu_actions`, `text_context_menu_selection_state`, `text_context_menu_copy`, `text_context_menu_delete`, `text_context_menu_readonly`).
  - Logs: `SCREENSHOT_MODE_MENU_ACTION takeNewScreenshot(mode=ActiveWindow)`, `SPECTACLE_CAPTURE_REQUEST mode=4`, `SPECTACLE_RECORDING_MENU_START mode= 1 pointer= false invoked= true state= 1`, `RECORDING_MODE_MENU_ACTION startRecording(mode=1 index=1 checked=0)`, `TEXT_CONTEXT_MENU_ACTION kind=4/6`.
- `fixtures/spikes/spectacle-qt-export.log`: **`EXPORT_TEST_RESULT pass= 138 fail= 0`** (`error_message_no_leftover_dialog`, `error_message_gui_dialog`, `error_message_dbus_dialog`, `error_message_background_stderr_only`); logs `SPECTACLE_ERROR_MESSAGE start_mode= 0/1/2`, `SPECTACLE_ERROR_DIALOG shown=1 start_mode= 0/2` (nenhum diálogo em `start_mode=1`).
- `fixtures/spikes/spectacle-qt-settings-dialog.log`: **26/0**; `fixtures/spikes/spectacle-main-probe.log`: regressão F8.2/F8.3 verde (`capture_gui`/`capture_bg`/`record`).
- `cargo test --workspace`: **447 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **341/495 verdes** (**MNU 26/26**).

### Decisões e observações (F7.8)

- **Atalhos globais:** sem daemon KGlobalAccel/sessão D-Bus (probes offscreen), os menus usam os defaults do catálogo; com sessão, lêem os atalhos atuais via `KGlobalAccelClient`. `SPECTACLE_SHORTCUTS_DEFAULTS_ONLY=1` fixa os defaults em testes.
- **Fila QML → main:** botões do DialogPage e itens do ScreenshotModeMenu chamam `SpectacleCore.takeNewScreenshot()`, que enfileira o `captureMode` em `capture_flow`; o loop do binário drena e executa a captura real/fake com o mesmo pipeline do `AppCommand::Capture` (sem duplicar quando a captura veio da CLI).
- **Erros (MNU-24):** o `ExportManager` mantém a mensagem inline em GUI (comportamento já coberto pelo `export_probe`) e adicionalmente mostra o `QMessageBox` crítico como o `KMessageBox::error` original em GUI/D-Bus; background nunca abre diálogo (stderr). `QMessageBox` é não-bloqueante (`show` + `WA_DeleteOnClose`) para não travar probes offscreen.
- **Restantes F7:** `I18N-02..05/07..13` (traduções das novas strings F6/F7 e catálogos runtime), `SYS-15` (animação de atraso/Unity progress), `SYS-22` (keepalive) e `PKG` parciais; F8.6 (overlay de região real, validação ao vivo KWin→PipeWire, cutover final).

## F7.9 — I18N completo (catálogos runtime, pt_BR/en, menus/notificações/erros, RTL, acessibilidade, tema e troca de idioma)

### Arquivos / mudanças (F7.9)

- `crates/spectacle-qt/core_factory.cpp/.h` — runtime de tradução KI18n (domínio `spectacle`): `spectacle_qt_i18n_text(context,text)` / `_text_plural` (com `keepPlaceholders` para preservar `%1..%9` e evitar `(I18N_ARGUMENT_MISSING)`/`(I18N_EXCESS_ARGUMENTS_SUPPLIED)`), `_text_any` (fallback por contextos usuais), `_available_languages` (`availableDomainTranslations`), `_add_locale_dir` e `_apply_language` (`QLocale::setDefault` + `KLocalizedString::setLanguages` + `QEvent::LanguageChange`). `sharedQmlEngine()` registra `SPECTACLE_LOCALE_DIR` (separado por `:`) e `../share/locale` em `KLocalizedString::addDomainLocaleDir("spectacle", ...)`. `spectacle_qt_ensure_icon_theme()` define fallback Breeze e caminhos padrão de ícones (I18N-10).
- `crates/spectacle-qt/src/i18n.rs` — ponte Rust ↔ KI18n (`tr`, `tr_plural`, `tr_any`, `available_languages`, `apply_language`), registrada em `build.rs`.
- `crates/spectacle-qt/src/menus.rs`, `menu_shim.cpp`, `capture_mode_model.rs`, `recording_mode_model.rs`, `shortcuts_editor.rs` — menus (Options/Help/Export/Modos/Contexto), tooltips, label "Delay:"/"No Delay", rótulos de modos e nomes das 10 ações de atalho traduzidos com os contextos do catálogo (`@action`, `@action:menu`, `@option:check for screenshots`, `@info:tooltip`, `@action in capture mode section`, `@item recording mode`, `@action global shortcut`, `@title:menu`, etc.).
- `crates/spectacle-qt/capture_window.cpp` — `setTextRenderType(QQuickWindow::NativeTextRendering)` (I18N-11), títulos `@title:window` (`%1 second(s)`, `Unsaved`), título "Configure Spectacle", diálogos de ajuda (Switch Language/About) e aplicação do idioma recarrega `QQmlEngine::retranslate()` (I18N-12).
- `crates/spectacle-qt/src/export_manager.rs` — `set_error`/`push_inline`/`push_progress`/`push_success_message` traduzem mensagens e templates; `core.rs` traduz OCR inline/notificação, falha de gravação, título de gravação e subtítulos da bandeja; `export_shim.cpp`, `recording_shim.cpp` e `ocr_shim.cpp` traduzem notificações (textos/ações), títulos e tray com os mesmos contextos do upstream (I18N-03/13).
- `packaging/locales/pt_BR.po` — +36 entradas novas (menus Help/Options/Export/contexto, textos de notificação HTML, About/idioma, Apply/OK/Defaults/Browse…, `%1pt %2`, etc.); `packaging/locales/en.po` — catálogo fonte completo (439 msgids, `msgstr = msgid`, plural forms); `msgattrib --untranslated` = **0** em ambos; 58 `.po` compilam com `msgfmt --check`.
- QML: `TtToolButton.qml` (`Accessible.role: Button`, `Accessible.name: text`, `Accessible.description`), `InlineMessageList.qml` (`Accessible.role: AlertMessage`, `Accessible.name: model.text`), `DialogPage.qml` (`focus: true`, `Accessible.name` nos botões Configure/Help).
- `crates/spectacle-qt/i18n_selftest.cpp/.h`, `examples/i18n_probe.rs`, `scripts/i18n_probe.sh` — probe pt_BR com staging dos 58 `.mo` via `SPECTACLE_LOCALE_DIR`; `qml_tooltips.rs` ampliado (RTL/elide/wrap/accessible/native metrics).

### Evidências F7.9

- `fixtures/spikes/spectacle-i18n-probe.log`: `i18n_catalogs compiled=58 bad=0 ... untranslated_pt_BR=0 untranslated_en=0`; `I18N_LANGUAGES count= 59 sample= ar,ast,az,bg,ca,ca@valencia`; **`I18N_TEST_RESULT pass= 27 fail= 0`**; `i18n_probe_exit=0`:
  - `available_languages_58`, `rust_translate_new_f7_strings`, `plural_and_context_translations`
  - `native_text_rendering_enabled`, `window_title_preset_translated`, `text_metrics_and_scalable_button_sizes`
  - `qml_dialog_pt_BR_texts` ("Capturar imagem:", "Opções", "Atraso:", "Sem atraso", "Configurar Spectacle…", "Ajuda"), `locale_decimal_seconds_pt_BR` ("1,5 ... segundos"), `locale_date_token_pt_BR` ("janeiro")
  - `rust_options_menu_pt_BR`, `rust_help_submenu_pt_BR`, `shortcut_labels_pt_BR`, `capture_mode_menu_pt_BR`, `recording_mode_menu_pt_BR`
  - `recording_notification_pt_BR`, `recording_finishing_notification_pt_BR`, `screenshot_notification_pt_BR`, `ocr_notification_pt_BR`, `export_error_pt_BR`
  - `rtl_layout_mirroring`, `accessibility_tool_button_role_name`, `accessibility_inline_message_alert`, `accessibility_dialog_root_focus`
  - `theme_dark_palette_applied`, `theme_breeze_icons_available`, `runtime_language_switch_reloads_texts`
- Regressões: `pages_probe` **113/0**, `export_probe` **138/0**, `settings_probe` **26/0**, `ocr_probe` **63/0**, `scripts/f82_main_probe.sh` verde (F8.2/F8.3).
- `cargo test --workspace`: **448 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **353/495 verdes** (**I18N 13/13**).

### Decisões e observações (F7.9)

- **Placeholders:** KI18n marca `%n` como argumento faltante/sobrando em `toString()`; os helpers de tradução para Rust/C++ preservam `%1..%9` literais e deixam a formatação para `QString::arg`/`replace`, permitindo traduzir templates HTML/notificações e mensagens de erro sem alterar a API.
- **Contextos:** as novas entradas foram adicionadas aos catálogos com os mesmos contextos usados pelo `tr`/`i18n*` (incluindo `@option:check for screenshots/recordings`, `@action in capture mode section`, `@item recording mode`, `@action global shortcut`, `%1 is the filename`); `tr_any` cobre mensagens antigas cujo chamador não carrega o contexto explícito.
- **Runtime dos 58 catálogos:** `packaging/install.sh` continua compilando os `.po`→`.mo` no prefixo; em execuções fora do prefixo (probes/Flatpak) `SPECTACLE_LOCALE_DIR` adiciona o diretório explicitamente ao domínio `spectacle` do KI18n; `availableDomainTranslations` confirmou os 58 locales (+ `en_US` fonte) no probe.
- **Troca de idioma:** o diálogo do Help aplica `QLocale::setDefault` + `KLocalizedString::setLanguages` + `LanguageChange` e chama `retranslate()` do engine; o probe confirma textos QML voltando de inglês para pt_BR em runtime.
- **Restantes F7:** `SYS-15` (animação de atraso/Unity progress) e `SYS-22` (keepalive); F8.6 (PKG parciais, overlay de região real, validação KWin→PipeWire ao vivo, cutover).

## F7.10 — SYS-15 (Unity Launcher + animação de atraso) e SYS-22 (keepalive do processo)

### Arquivos / mudanças (F7.10)

- `crates/spectacle-app/src/launcher.rs` — `LauncherProgress`/`LauncherUpdate`/`LauncherTick` puros: `start(delay_ms)` (Started + Progress(0.0)), `advance(elapsed_ms)` (Progress quando muda, Stopped + `finished` ao atingir a duração), `cancel()` (Stopped), `progress`/`remaining_ms`/`is_running`; delay 0 não mostra progresso. 4 testes unitários.
- `crates/spectacle-app/src/keepalive.rs` — `KeepaliveCounters`/`KeepaliveKind` (`Notification`/`Recording`/`Ocr`): acquire/release saturantes, total, `is_active`, `active_kinds`; teste unitário.
- `crates/spectacle-app/src/lib.rs` — `AppActor` ganha `launcher: LauncherProgress` e `keepalive: KeepaliveCounters`; métodos `begin_launcher_delay`/`advance_launcher_delay`/`cancel_launcher_delay`/`launcher_progress`, `acquire_keepalive`/`release_keepalive`/`keepalive_counters`/`keepalive_active`/`active_keepalive_kinds`, `should_exit(had_window, window_count, runtime_keepalive)`. Gravação adquire keepalive `Recording` ao iniciar (CLI/atalho/D-Bus) e libera ao finalizar (qualquer ativação/atalho); notificação/OCR contam separadamente. +3 testes (`actor_recording_keepalive_tracks_start_and_finish`, `should_exit_respects_recording_notification_ocr_and_runtime_keepalive`, `actor_launcher_delay_emits_unity_progress_sequence`).
- `crates/spectacle-qt/src/bin/spectacle.rs` — `PendingCapture` + `schedule_or_run_capture`/`advance_pending_capture`: `Capture` com `delay_ms > 0` agenda a captura, emite `SPECTACLE_MAIN_DELAY start/done` e traduz `LauncherUpdate` para `spectacle_ipc::reset/started/progress/stopped_properties()` via `emit_unity_launcher_update` no barramento (se primário), com tick limitado a ~16 ms; `Quit`/novo atraso cancelam a animação (`stopped`). O loop drena a captura QML (com `Settings.captureDelay`) pelo mesmo caminho.
- `crates/spectacle-qt/src/bin/spectacle.rs` + `core_factory.cpp/.h` + `src/main_runtime.rs` — SYS-22: `spectacle_qt_main_keepalive_active()` expõe o `QEventLoopLocker` de notificações/OCR (`spectacle_qt_export_event_loop_held`); o loop só encerra com `actor.should_exit(had_window, windows, runtime_keepalive || pending_capture.is_some())`, registra `SPECTACLE_MAIN_KEEPALIVE active/hold` e inclui `keepalive=` no `SPECTACLE_MAIN_PROBE result=timeout`.
- `scripts/f82_main_probe.sh` — nova seção SYS-15/SYS-22: `--background -f -d 300 -o delayed.png` + `dbus-monitor` do sinal `com.canonical.Unity.LauncherEntry.Update`, resumo `unity_update_signals/visible_true/false/progress_max`, PNG atrasado; gravação fake via gdbus registra `SPECTACLE_MAIN_KEEPALIVE active=true kinds=recording` e `keepalive=recording`.

### Evidências F7.10

- `fixtures/spikes/spectacle-main-probe.log`:
  - SYS-15: `SPECTACLE_MAIN_CMD capture ... delay_ms=300 start_mode=Background`, `SPECTACLE_MAIN_DELAY start ms=300`, `SPECTACLE_LAUNCHER_UPDATE kind=started`, **16** `kind=progress` (`0.0000`, `0.0667`, `0.1367`, …), `kind=stopped`, `SPECTACLE_MAIN_DELAY done ms=300`, `SPECTACLE_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 viewer=false output=.../delayed.png`, `PNG image data, 320 x 200, 8-bit/color RGBA`.
  - D-Bus real (`dbus-monitor`): **`unity_update_signals=19`**, path `/org/kde/Spectacle`, interface `com.canonical.Unity.LauncherEntry`, member `Update`; `unity_visible_false=2` (reset + stopped), `visible_true=1`, `progress_max=1`; amostras `double 0` → `0.0666667` → `0.136667` → … → `1`.
  - SYS-22: `SPECTACLE_MAIN_CMD start_recording mode=Screen ...`, `SPECTACLE_MAIN_KEEPALIVE active=true kinds=recording`, `SPECTACLE_MAIN_PROBE result=timeout commands=1 events=1 dialogs=false windows=0 primary=true recording=screen keepalive=recording`; captura background sem keepalive mantém `result=background commands=1 windows=0` e sai.
- `crates/spectacle-app`: **16 testes** verdes (4 launcher, 1 keepalive, AppActor +3). `cargo test --workspace`: **456 testes**; `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Regressões: `pages_probe` 113/0, `export_probe` 138/0, `settings_probe` 26/0, `ocr_probe` 63/0, `i18n_probe` 27/0.
- `MATRIZ-PARIDADE.md`: **355/495 verdes** (**SYS 20/25**: `SYS-15` e `SYS-22` novos).

### Decisões e observações (F7.10)

- **Delay não bloqueia o loop:** a captura com atraso vira `PendingCapture` no main e o loop avança a animação a cada quadro (~16 ms), mantendo eventos/QML/D-Bus vivos e emitindo os mesmos 4 tipos de atualização do `SpectacleCore.cpp` (reset no startup, `progress-visible=true` ao iniciar, `progress` 0..1, `progress-visible=false` ao parar).
- **Keepalive em duas camadas:** `AppActor` contabiliza gravação/notificação/OCR e decide saída via `should_exit`; o runtime C++ continua usando `QEventLoopLocker` (`spectacle_qt_export_hold/release_event_loop`) para notificações/OCR, exposto ao main por `main_runtime::keepalive_active()`. A gravação fake no main mantém `keepalive=recording` no log; notificações/OCR já eram cobertos por `export_probe`/`ocr_probe`.
- **Restantes F7:** `SYS-16` (RestartNever), `SYS-17` (activation token), `SYS-19`/`SYS-23` (ícone de janela/fallback), `SYS-21` (categoria de log `SPECTACLE_LOG`); F8.6 (PKG parciais, overlay de região real, validação KWin→PipeWire ao vivo, cutover).

## F7.11 — SYS restantes (sessão, activation token, tema/ícone, logging, window icon)

### Arquivos / mudanças (F7.11)

- `crates/spectacle-qt/core_factory.cpp/.h` — `spectacle_qt_install_session_management()` conecta `QGuiApplication::commitDataRequest` e `saveStateRequest` a `QSessionManager::setRestartHint(QSessionManager::RestartNever)` (chamado em `spectacle_qt_create_application`); `spectacle_qt_session_management_connected()`/`_restart_hint()` para probe. `spectacle_qt_capture_activation_token()` lê `XDG_ACTIVATION_TOKEN` e passa a `CaptureWindow::setActivationToken`; `spectacle_qt_main_capture_activation_token()` exposto ao main; `spectacle_qt_configure_logging()` interpreta `SPECTACLE_LOG` (`debug/all/1/true`, `info/warning/warn`, `0/false/off`) com `QLoggingCategory::setFilterRules`, e `spectacle_qt_log_message(level, message)` emite em `SPECTACLE_LOG` (`qCDebug/qCInfo/qCWarning/qCCritical`). `spectacle_qt_core_show_error_message` e `_show_viewer` usam a categoria/activation token.
- `crates/spectacle-qt/spectacle_debug.h/.cpp` — `Q_DECLARE_LOGGING_CATEGORY(SPECTACLE_LOG)` / `Q_LOGGING_CATEGORY(SPECTACLE_LOG, "spectacle")`, equivalente ao `ecm_qt_declare_logging_category(... IDENTIFIER SPECTACLE_LOG CATEGORY_NAME spectacle)`.
- `crates/spectacle-qt/capture_window.h/.cpp` — token estático `s_activationToken`/`s_lastAppliedActivationToken` e API `setActivationToken/hasActivationToken/lastAppliedActivationToken`; `showEvent()` define `XDG_ACTIVATION_TOKEN` antes do show base e limpa após; `setVisibilityForAll()` aplica o token a cada janela visível antes de mostrar e limpa ao final (fluxo fullscreen incluso). `spectacle_qt_ensure_icon_theme()` (I18N-10) cobre fallback Breeze + caminhos de ícone; `race`/`AboutData.program_logo="spectacle"` mantido no CLI, sem `setWindowIcon` (window icon nulo).
- `crates/spectacle-qt/menu_shim.cpp` — `spectacle_qt_create_application()` chama `spectacle_qt_ensure_icon_theme()`, `spectacle_qt_configure_logging()` e `spectacle_qt_install_session_management()` após criar `QApplication`.
- `crates/spectacle-qt/main_runtime.cpp/.rs` + `src/bin/spectacle.rs` — `capture_activation_token()` chamado no início de `execute_commands` (log `SPECTACLE_MAIN_ACTIVATION_TOKEN captured=1`), antes de `show_dialog`/`present_capture`/`show_viewer`.
- `crates/spectacle-qt/sys_selftest.cpp/.h`, `examples/sys_probe.rs`, `scripts/sys_probe.sh` — probe SYS-16/17/19/21/23 (7 checagens).

### Evidências F7.11

- `fixtures/spikes/spectacle-sys-probe.log`: **`SYS_TEST_RESULT pass= 7 fail= 0`** (`sys_probe_exit=0`), com `SPECTACLE_LOG=debug`:
  - `session_management_restart_never` (`SYS_SESSION connected= true restart_hint= 3` = `QSessionManager::RestartNever`);
  - `logging_category_spectacle_debug_enabled` (`spectacle: SPECTACLE_LOG_CATEGORY name= spectacle env= debug debug_enabled= true`; linhas `spectacle: SPECTACLE_LOG_DEBUG/INFO/WARNING probe=ok`);
  - `logging_env_toggles_category` (off desabilita debug, debug reabilita);
  - `activation_token_applied_and_cleared` (`SYS_ACTIVATION_TOKEN applied= sys-probe-token-17 env_after_show_empty= true`) e `activation_token_absent_is_noop`;
  - `theme_breeze_fallback_and_icons` (`fallback= breeze`, `spectacle_icon= true`, `camera_icon= true`, search paths com `/usr/share/icons`);
  - `no_window_icon_pixmaps` (`SYS_WINDOW_ICON null= true`); `AboutData.program_logo=spectacle` já coberto por `about_data_matches_main_cpp_metadata` (`spectacle-cli` 50 testes).
- Regressões: `pages_probe` **113/0**, `export_probe` **138/0**, `settings_probe` **26/0**, `ocr_probe` **63/0**, `i18n_probe` **27/0**, `spectacle-main-probe.log` F8.2/F8.3/F7.10 verde (captura fake GUI/background/atraso Unity/gravação/keepalive).
- `cargo test --workspace`: **457 testes** (F8.6); `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- `MATRIZ-PARIDADE.md`: **367/495 verdes** após F8.6 (PKG 14/14) e **391/495** após F9.1/F9.2 (OVL 35/38, EXP 46/46) (**SYS 25/25**: `SYS-16`, `SYS-17`, `SYS-19`, `SYS-21`, `SYS-23` novos).

### Decisões e observações (F7.11)

- **Sessão:** as duas conexões (`commitDataRequest`, `saveStateRequest`) são instaladas uma única vez em `create_application` e o probe verifica o flag de sucesso + o valor `RestartNever` (3); não é possível construir `QSessionManager` fora do `QGuiApplication` para disparar o sinal no offscreen.
- **Activation token:** seguindo `SpectacleWindow.cpp`, o token é copiado do ambiente na ativação e reaplicado em `XDG_ACTIVATION_TOKEN` antes de mostrar cada janela, sendo limpo do ambiente e do estado após o show; `setVisibilityForAll` cobre múltiplas janelas/fullscreen.
- **Logging:** a categoria Qt `spectacle` segue o padrão ECM/`DebugUtils.h`; `SPECTACLE_LOG` funciona como atalho além de `QT_LOGGING_RULES`; warnings/infos relevantes continuam no stderr e os erros do Core passam pela categoria.
- **Tema/ícone:** `QIcon::fallbackThemeName() == "breeze"` com fallback para `/usr/share/icons`; nenhum `setWindowIcon`/pixmap extra é criado (o logo fica no `AboutData`).
- **F7 concluída** em SYS/MNU/I18N/SET/CFG/CLI/DB/ANN/OCR; `PKG-01/02/06/08/10/11/14` e F8.6 (overlay de região real, validação KWin→PipeWire ao vivo, cutover/rollback) fechados em `docs/F8-STATUS.md` (PKG 14/14; após F9.1/F9.2 OVL 35/38, EXP 46/46, matriz 391/495, workspace 459 testes).
