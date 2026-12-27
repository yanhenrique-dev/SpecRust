# Matriz de Paridade — Spectacle 6.8.80 (C++) → Rust (Trilha A)

> **Como usar:** cada linha é um contrato observável. Status: `[ ]` pendente · `[~]` em andamento · `[x]` verde (implementado + teste + evidência) · `[!]` exceção aceita por escrito.
> **Regra:** nenhum PR fecha item sem teste correspondente e link da evidência. Itens novos entram com ID novo (não renumerar).
> **Fonte v1:** caminhos relativos a `../spectacle-master/`.
> **Alvo Rust:** trilha A (Rust + casca QML/CXX-Qt); a coluna “Alvo” pode citar o crate/componente.

## Resumo

| Seção | Itens | Verdes |
|---|---:|---:|
| CLI | 32 | 32 |
| DB | 21 | 21 |
| CAP | 36 | 36 |
| OVL | 38 | 38 |
| ANN | 40 | 40 |
| EXP | 46 | 46 |
| REC | 38 | 38 |
| OCR | 28 | 28 |
| UID | 24 | 24 |
| UIV | 36 | 36 |
| SET | 33 | 33 |
| MNU | 26 | 26 |
| SYS | 25 | 25 |
| CFG | 45 | 45 |
| I18N | 13 | 13 |
| PKG | 14 | 14 |
| **Total** | **495** | **495** |

> **Evidências F3 (OVL-06..OVL-16):** `docs/F3-STATUS.md`, `crates/spectacle-domain/src/selection.rs` (12 testes) e `fixtures/spikes/spectacle-qt-selection.log` (32 checagens QML offscreen).
> **Evidências F3.2:** `docs/F3-STATUS.md`, `fixtures/spikes/spectacle-qt-geometry.log` (23 checagens) e `fixtures/spikes/spectacle-qt-overlay.log` (35 checagens do overlay real offscreen).
> **Evidências F3.3:** `fixtures/spikes/spectacle-qt-models.log` (35 checagens) e `fixtures/spikes/spectacle-qt-pages.log` (36 checagens: DialogPage/ViewerPage reais offscreen).
> **Evidências F3.4:** `docs/F3-STATUS.md` — Geometry 33/0, Pages 42/0 (com OptionsHarness), i18n KF6 via KLocalizedQmlContext, atalhos/paleta/tamanhos do CaptureWindow.
> **Evidências F3.5:** `fixtures/spikes/spectacle-qt-overlay.log` (49/0: multi-tela, `allExposed`→`reset`, títulos/visibilidade, `screenRemoved`), `spectacle-qt-pages.log` (63/0: Dialog fixo/reativo/paleta, Viewer mínimo/paleta/`[ViewerWindow]`), `spectacle-qt-models.log` (39/0: fiação plataforma→modelos), `spectacle-qt-selection.log` (32/0), `spectacle-qt-geometry.log` (33/0) e `spectacle-qt-settings.log` (golden F1); `kwindowconfig-viewerwindow.log` (chaves `[ViewerWindow]` lidas pelo `KWindowConfig` C++); `docs/F3-STATUS.md` (seção F3.5).
> **Evidências F7.1:** `fixtures/spikes/spectacle-cli-crate.log` (**49 testes** do crate puro `spectacle-cli`: help/help-all/version/author/license,parser clap das 23 opções + alias `-t`, erros no formato do QCommandLineParser com código 1, precedência de modos, defaults Gui/DBus vs Background, captura/gravação, `-E` existente/ausente, `export_actions` e overrides `SPECTACLE_IMAGE_PLATFORM`/`SPECTACLE_VIDEO_PLATFORM`), `fixtures/spikes/spectacle-cli-probe.log` (**20/0** do `cli_probe`: `--help` e `--help-all` idênticos ao oráculo C++ 6.8.4 em inglês normalizado, removendo apenas o alias legado `-t` removido no snapshot 6.8.80; `--version` claro `spectacle 2.0.0 (base Spectacle 6.8.80)`; `--author`/`--license` idênticos ao oráculo; todas as opções curtas/longas/valores/combinadas; `-t` oculto na ajuda + aviso de depreciação; erros `Unknown option`/`Missing value`/`Unexpected value` com exit 1; precedência de modos e defaults por modo; `--scaled` sem `-f`, `-R` inválido, `-w`/delay/KWin vs XCB; `-E` existente/ausente; ações de exportação; overrides de plataforma), `fixtures/help/spectacle-cli-{help-en,help-all-en,version,author,license}.txt` (saídas golden geradas pelo probe) e `docs/F7-STATUS.md`; `docs/adr/0012-cli-compatibilidade.md`.
> **Evidências F8.5:** `fixtures/spikes/f84-release-assets.log` (SBOM CycloneDX 1.4 com **164 componentes** via `scripts/generate_sbom.py`; YAML de `ci.yml`, `release.yml` e Flatpak parseado; `PKGBUILD`/scripts com sintaxe ok; ícone SVG + 3 WebP de gravação — pulse animado — e `LICENSES/GPL-2.0-or-later.txt`/`THIRD-PARTY.md`/`CHANGELOG.md`), `fixtures/spikes/f84-package-probe.log` (instalação com **75 arquivos**, 58 locales, 4 ícones, 2 licenças, `--version`, uninstall → `remaining_files=0`, tarball + SHA-256), `fixtures/spikes/f84-dual-run.log` (C++ `/usr/bin/spectacle --version` = `spectacle 6.8.4` vs Rust `2.0.0 (base Spectacle 6.8.80)`; `cli_probe` 20/0; `spectacle-config` 30 testes; help smoke) e `docs/CUTOVER-ROLLBACK.md`.
> **Evidências F8.6:** `fixtures/spikes/f84-reproducible-build.log` (PKG-01: Rust 1.100.0 fixo, `vendor/qt-build-utils` com patch de `rcc`/ordem de módulos, `binary_reproducible=1`, `tarball_reproducible=1`; `docs/BUILD-REPRODUCIBLE.md`), `fixtures/spikes/f84-package-probe.log` (PKG-02/06/08/14: **83 arquivos**, 58 locales, 4 ícones, 10 licenças completas + `RUST-CRATES.md` 163 crates/0 UNKNOWN, smoke QML offscreen do binário instalado, uninstall 0 arquivos; `makepkg` real `makepkg_exit=0` com `.pkg.tar.zst` de 225 entradas; `.deb` real via `ar` com 83 arquivos/58 locales/10 licenças executável), `fixtures/spikes/f84-release-probe.log` (PKG-10: workflow atualizado, SBOM CycloneDX 1.4 164 componentes, `SHA256SUMS`, smoke offscreen + X11/Xvfb), `fixtures/spikes/f84-rollback-probe.log` (PKG-11: C++ 6.8.4 reutilizado com hash inalterado, `kreadconfig6` lê o `spectaclerc` Rust antes/depois, uninstall 0 arquivos), `fixtures/spikes/f84-kwin-live-probe.log` (F8.6: KWin 6.8.4 virtual headless, captura real ScreenShot2 `backend=kwin` PNG 320×200, overlay de região recortado 120×80, gravação real `zkde_screencast_unstable_v1`+KPipeWireRecord WebM VP9 320×200 salvo), `fixtures/spikes/spectacle-main-probe.log` (overlay de região com imagem real/auto-aceite e crop 120×80), regressões pages 113/0, export 138/0, settings 26/0, ocr 63/0, annotation 71/0, overlay 50/0, models 44/0, selection 32/0, geometry 33/0, i18n 27/0, sys 7/0; workspace **457 testes**; `cargo fmt --check`/`cargo clippy -D warnings` limpos; PKG **14/14**, total **367/495**.
> **Evidências F9.1:** `fixtures/spikes/spectacle-qt-overlay.log` (`scripts/overlay_probe.sh`, **OVERLAY_TEST_RESULT pass= 80 fail= 0**): OVL-03 (`overlay_mask_quarter_black_empty`, `overlay_mask_half_selected_four_rects`, `overlay_mask_light_color_white`), OVL-04 (`overlay_dashed_outline_active_dpr`, `overlay_dashed_outline_inactive_tool_colors`), OVL-05 (`overlay_handles_hidden_empty`, `overlay_handles_hidden_while_dragging`, `overlay_eight_handles_visible_after_drag`), OVL-17 (`overlay_magnifier_shift_and_bounds`, `overlay_magnifier_never_always_modes`), OVL-18 (`overlay_drag_size_label_raw`), OVL-19 (`overlay_selection_hint_visible`, `overlay_selection_hint_hidden_with_selection`), OVL-21 (`overlay_main_toolbar_image_actions`, `overlay_video_toolbar_record_cancel`, `overlay_toolbars_allowed_with_selection`), OVL-22 (`overlay_toolbars_allowed_with_selection`), OVL-23/24 (`overlay_crop_button_maps_to_none_tool`, `overlay_annotations_toolbar_and_options_anchor`), OVL-25 (`overlay_toolbar_drag_remembers_position_and_z`), OVL-26 (`overlay_allow_toolbars_empty_hover`, `overlay_allow_toolbars_false_while_dragging`), OVL-27 (`overlay_toolbar_autoposition_main_and_finalizer`, `overlay_toolbar_finalizer_flips_near_bottom`, `overlay_toolbar_main_hides_on_collision`), OVL-30 (`overlay_toolbar_actions_trigger` Accept/Save/SaveAs/Copy), OVL-31 (`overlay_cancel_keeps_previous_viewer`, `overlay_escape_closes_capture_window`), OVL-32 (`overlay_window_shortcuts_registered`, `overlay_preferences_shortcut_opens_dialog`, `SPECTACLE_CAPTURE_REQUEST mode=1` para Ctrl+N, `HELP_MENU_ACTION kind=1` para F1), OVL-33 (`overlay_cancel_keeps_previous_viewer` com título `Unsaved*`/viewer preservado + `multi_initial_title_synced`/`multi_previous_title_restored`), OVL-36 (`overlay_dashed_outline_active_dpr` + `fixtures/spikes/spectacle-qt-geometry.log` com `dprRound`/`dprCeil`/`dprFloor`), OVL-37 (`overlay_rtl_mirroring`); `fixtures/spikes/spectacle-qt-annotation.log` (`annotation_probe` **72/0**, `crop_tool_help_hint_visible` para OVL-20); regressões pages 113/0, export 138/0, settings 26/0, ocr 63/0, i18n 27/0, sys 7/0; restam em OVL apenas OVL-01 (multi-tela/recorte), OVL-28 e OVL-29 (overlay de gravação de região/LayerShell); matriz **387/495** (OVL **35/38**).
> **Evidências F9.2:** `fixtures/spikes/spectacle-qt-settings-dialog.log` (**27/0**: `image_quality_follows_format_capability`, `image_quality_formats_detected` cobre PNG/EXR sem qualidade e JPEG/WebP detectados por `QImageWriter::supportsOption(Quality)` + spinbox QML; EXP-08), `fixtures/spikes/spectacle-config-crate.log` (**32 testes**: `first_run_localized_defaults_are_persisted_once` e `explicit_template_and_location_are_not_overwritten` — pastas `translatedScreenshotsFolder`/`translatedScreencastsFolder` e prefixos de template traduzidos persistidos uma única vez, sem sobrescrever local/template explícitos; EXP-20) + `fixtures/spikes/spectacle-i18n-probe.log` (**28/0**: `first_run_localized_defaults_once_pt_BR` com `Captura_de_tela_`/`Gravação_de_tela_` e `Capturas de tela`/`Capturas de vídeo` gravados no `spectaclerc` em pt_BR), `fixtures/spikes/spectacle-qt-export.log` (**140/0**: +`copy_path_remote_url` e `export_video_copy_path_remote_url` copiando URL remota no clipboard; EXP-29), `fixtures/spikes/spectacle-qt-annotation.log` (**72/0**: `new_capture_clears_edit_existing_url` verifica título `Unsaved*` em nova captura e `accept_overlay_crops_shared_document_and_exports` verifica título do viewer atualizado para o nome do arquivo salvo; EXP-44), regressões overlay 80/0, pages 113/0, ocr 63/0, sys 7/0 e main probe verde; EXP **46/46**, matriz **391/495**.
> **Evidências F9.3:** UID **24/24** e UIV **36/36** fechados com `fixtures/spikes/spectacle-qt-pages.log` (**PAGES_TEST_RESULT pass= 161 fail= 0**): UID (`dialog_window_title_app_name`, `dialog_screenshot_grid_layout`, `dialog_inline_message_list_header`, `dialog_capture_checkbox_tooltips`, `dialog_capture_mode_shortcuts_tooltip`, `dialog_window_drag_handler`, `dialog_config_help_buttons_open`, `dialog_preferences_shortcut_opens_dialog`, `dialog_tabs_text_icon_checked`, `dialog_recording_tab_disabled_without_support`, `dialog_recording_tab_checked_after_switch`, `dialog_recording_grid_layout`, `dialog_recording_mode_buttons`, `dialog_recording_settings_bindings`, `dialog_recording_settings_tooltips`, `dialog_capture_settings_bindings`, `dialog_delay_spinbox_contract` com `DoubleValidator` 0..99/2 casas, `dialog_audio_disabled_for_webp`, `dialog_audio_disabled_accessible_description`, `dialog_audio_unsupported_message_visible`, `dialog_audio_restored`, e clique em `Cancel (N seconds)` emitindo `SPECTACLE_CAPTURE_CANCEL requested=1`) e UIV (`viewer_header_toolbar_button_grid`, `viewer_header_separator_between_actions`, `viewer_undo_redo_hidden_normal`, `viewer_undo_redo_annotating`, `viewer_image_actions_visibility`/`viewer_image_actions_enabled`, `viewer_menu_buttons_accessible_role_down`, `viewer_recording_menu_disabled_without_support`/`viewer_recording_menu_tooltip`, `viewer_edit_button_toggles_annotating`, `viewer_zoom_tooltip_alignment_parser`, `viewer_zoom_handlers_and_shortcuts` (Ctrl+wheel 120, PinchHandler, Ctrl+/-), `viewer_zoom_ctrl_wheel_120`, `viewer_zoom_clamps_min_max`, `viewer_pan_cursor_when_content_overflow`, `viewer_drag_mousearea_cursor_shapes`, `viewer_annotating_layout_and_footer`, `viewer_annotating_inline_geometry`, `viewer_normal_hides_annotating_bars`, `viewer_title_presets` (Timer/Unsaved/Saved/Modified/Previous/default), `viewer_window_shortcuts_registered`, `viewer_global_shortcuts_and_preferences`, `viewer_rtl_mirroring`, `viewer_resize_updates_root`, `viewer_video_action_buttons_and_bars`, `viewer_text_context_menu_fields`, `main_error_opens_dialog_with_inline_error`; logs `SPECTACLE_CAPTURE_REQUEST mode=...` e `HELP_MENU_ACTION kind=1`). `fixtures/spikes/spectacle-main-probe.log`: UID-08 cancelamento real do atraso (`SPECTACLE_MAIN_DELAY start ms=3000`, `SPECTACLE_MAIN_CANCEL_TRIGGER after_ms=150`, `SPECTACLE_CAPTURE_CANCEL requested=1`, `SPECTACLE_LAUNCHER_UPDATE kind=stopped`, `SPECTACLE_MAIN_DELAY canceled ms=3000`, `cancel_output_exists=0`), UID-24 (`launchAction=DoNotTakeScreenshot` → `SPECTACLE_MAIN_CMD open_dialog start_mode=Gui`, `dialogs=true windows=1`; `-l`/OpenWithoutScreenshot já cobertos) e UIV-36 (`SPECTACLE_MAIN_CAPTURE_ERROR`, `SPECTACLE_ERROR_MESSAGE start_mode= 0`, `SPECTACLE_ERROR_VIEWER shown=1 inline=1`, `dialogs=true windows=1`). Testes Rust: `capture_flow::cancel_request_is_consumed_once` e 7 testes em `qml_tooltips` (tooltips/accessibility, transições/anchor/zoom/DnD, `ButtonMenu` role+down, `TextContextMenuConnection` em zoom/stroke/número/templates/atalhos); regressões verdes: `overlay_probe` **80/0** (Escape/Preferences/Ctrl+N/F1 e cancelar preservando viewer), `annotation_probe` **72/0** (hint do CropTool e undo/redo por profundidade), `ocr_probe` **63/0** (Extract Text desabilitado em Processing), `export_probe` **140/0** (DnD imagem/vídeo), `settings_probe` **27/0**, `i18n_probe` **28/0**, `sys_probe` **7/0**, workspace **463 testes**, fmt/clippy limpos; matriz **445/495** (UID **24/24**, UIV **36/36**; restam CAP 0/36, OVL 35/38, REC 27/38).
> **Evidências F9.4:** REC **38/38** fechado. `fixtures/spikes/spectacle-qt-export.log` (**147/0**): `recording_locker_held_and_tray_icon_mode` (locker de event loop + ícone WebP started/pulse/static ou fallback `media-record`), `recording_tray_click_finishes` (clique na bandeja → Rendering/Finished, notificação `recordingSaveInProgress`, limpeza de tray/locker), `recording_tray_fallback_without_webp` (mensagem de WebP ausente + ícone `media-record`), `recording_audio_gated_by_format_in_core` (WebP ignora `videoRecordSystemAudio`/`videoRecordMicrophone` e usa título sem “with Sound”), `recording_explicit_output_url_moves_and_formats` (`startRecordingWithOutput` grava em `.mp4` local, escolhe H264 e exporta sem mover), `recording_output_url_errors` (URL `sftp://` → “Output file URL is not a local file”; extensão `.mkv` → “Unsupported video format”), `recording_minimize_intersecting_windows` (minimiza janelas visíveis intersectantes, esconde fullscreen antes, preserva janelas do Spectacle e de fora) e `recording_saved_sets_video_mode_and_tray_cleanup` (nome por template `Screencast_<yyyy>...`, sem locker/tray). `fixtures/spikes/spectacle-main-probe.log`: REC-05/24 gravação Region via overlay em modo vídeo + ativação durante gravação (`RECORDING_EVENT output path=/tmp/Spectacle.XXXXXX/Screencast_...webm mode=Region`, `RECORDING_EVENT region requested`, `RECORDING_EVENT region overlay shown windows=1`, `CAPTURE_EVENT accepted video recording region rect=10,20 120x80`, `RECORDING_EVENT locker active= true`, `SPECTACLE_MAIN_CMD finish_recording`, `RECORDING_EVENT saved+exported`, `RECORDING_EVENT locker active= false`, `SPECTACLE_MAIN_RECORDING finished`, arquivo WebM com `fake-recording`); REC-32 X11 (`RECORDING_EVENT failed: Screen recording is not available on X11.`, `SPECTACLE_ERROR_MESSAGE`/`SPECTACLE_ERROR_DIALOG`, `keepalive=none`). `fixtures/spikes/f84-kwin-live-probe.log`: KWin 6.8.4 virtual headless com os três streams reais `stream_output`/`stream_region`/`stream_window` (`kwin_screencast_pipewire=ok` VP9 320×200; `kwin_screencast_region=ok` KWinRegion_*.webm VP9 120×80; `kwin_screencast_window=ok` KWinWindow_*.webm VP9 320×200; `RECORDING_EVENT minimize skipped target=spectacle caption=Some("Spectacle") desktop=Some("org.kde.spectacle")`). Testes de crate: `fixtures/spikes/spectacle-record-kwin-crate.log` (**45 testes**: `screen_recording_emits_minimize_event_for_selected_screen`, `window_recording_forwards_geometry_caption_desktop_and_skips_own`, `audio_is_gated_by_format_support`, `queued_start_while_stream_in_flight_is_serialized`, `recorder_errors_abort_start_and_close_stream`, `stream_closed_emits_mode_specific_failure_and_finishes`), `fixtures/spikes/spectacle-app-crate.log` (**17 testes**: `activation_while_recording_finishes_recording`, `recording_finished_clears_state_and_keepalive`), `recording` (mensagem X11, URL de saída, template) e `capture_flow::recording_finished_request_is_consumed_once`. Regressões verdes: pages **161/0**, overlay **80/0**, annotation **72/0**, ocr **63/0**, settings **27/0**, i18n **28/0**, sys **7/0**, workspace **470 testes**, fmt/clippy limpos; matriz **456/495** (REC **38/38**; restam CAP 0/36 e OVL-01/28/29).
> **Evidências F9.5:** OVL **38/38** fechado. `fixtures/spikes/spectacle-qt-overlay.log` (**84/0**): `overlay_window_frameless_fullscreen_flags` (Frameless/NoDropShadow/ExpandedClientAreaHint = MaximizeUsingFullscreenGeometryHint, `xdg_toplevel=region-editor`, geometria igual à tela, sem input transparente inicial), `overlay_screen_filter_image_and_video` (OVL-01: 3 telas sintéticas — imagem vazia/vídeo incluem todas; `imageRect` parcial inclui 0,1; recorte na primeira inclui só 0), `overlay_recording_prepare_transparent_layer_config` (OVL-28: `prepareRecordingOverlays` configura 2 overlays visíveis fullscreen com `WindowTransparentForInput`, `WindowStaysOnTopHint`, frameless/no-shadow/expanded; `closeOnDismissed=true`, `layer=LayerOverlay`, âncoras top+bottom+left+right, `exclusiveZone=-1`, `keyboardInteractivity=None`, tela correspondente — propriedades reais de `LayerShellQt::Window::get` quando `SPECTACLE_QT_LAYERSHELLQT` está compilado) e `overlay_recording_dashed_outline_and_bars_hidden` (OVL-29: durante gravação `isRecording=true`, máscaras com opacidade 0, `allowToolbars=false`, barras principal/finalizadora/anotações/dica ocultas, `root.enabled=false`, `selectionRectangle` visível com `dashSvgPath` não vazio, `dashColor == palette.active.base` e dimensões > 0). `fixtures/spikes/spectacle-main-probe.log`: overlay de região de imagem com filtro de telas (`SPECTACLE_MAIN_REGION overlay shown ... overlays=1 screens=1 image_rect=QRectF(0,0 320x200)`); gravação Region mostra `region overlay shown windows=1 screens=1`, `region overlay prepared windows=1`, `CAPTURE_EVENT accepted video recording region`, `saved+exported` e `region overlay closed windows=1` (overlay persiste durante a gravação). `fixtures/spikes/f84-kwin-live-probe.log`: KWin 6.8.4 virtual com LayerShellQt real — imagem `overlays=1 screens=1`, gravação Region com `region overlay shown/prepared/closed` e `kwin_screencast_region=ok` (VP9 120×80). Regressões: pages **161/0**, export **147/0**, annotation **72/0**, ocr **63/0**; workspace **470 testes**; fmt/clippy limpos; matriz **459/495** (OVL **38/38**; resta apenas CAP 0/36).
> **Evidências F9.6:** CAP **36/36** fechado. `fixtures/spikes/cap-probe.log` (`scripts/cap_probe.sh`) consolida: KWin ScreenShot3/ScreenShot2 via mock D-Bus (`kwin_mock_probe v3` **16/0**, `v2` **15/0**: detecção V3→V2, CaptureWorkspace/ActiveScreen/Screen/ActiveWindow/Interactive/Area, flags/options V3/V2, fd+metadados, scale/screen/caption, cancelamento `Error.Cancelled`, erro nome+detalhe e timeout normal medido em 4001 ms; conexão interativa com 60 s), KWin live 6.8.4 ScreenShot2 (`f84-kwin-live-probe.log`: `platform=ImagePlatformKWin`, `grab_bits=77 shutter_bits=1 qml_grab_bits=77`, `CaptureScreen` por tela `screen=Virtual-0`, PNG 320×200, `-f --scaled` PNG 320×200, overlay região 120×80, `kwin_screencast_{pipewire,region,window}=ok`), XCB E2E em Xvfb 800×600 24-bit (`xcb_fixture` + `XCB_FIXTURE_EXPECT=1 xcb_capture_probe` **11/0**: pixels raiz/área/active screen, janela ativa A 200×150, `_NET_FRAME_EXTENTS` 220×175 com frame, `_NET_ACTIVE_WINDOW`, popup B 100×80 e cursor XFixes (29 px vermelhos), transient A+B+C recortado 230×170 com irmão C na stacking order e pixels fora transparentes, sombra 270×210 margem 40/blur, cursor no transient; `xcb_click_probe` **5/5**: timeout, botão 1→Capture, 2/3→Cancelled, roda 4+5 seguida de 1→Capture; Xvfb 16-bit workspace/área; unit profundidades 1/30), plataforma/Null/guarda (`SPECTACLE_IMAGE_PLATFORM` Null/KWin/inválido; `platform=ImagePlatformNull grab_bits=63 shutter_bits=3 qml_grab_bits=63`; erro `No capture backend available` em background/GUI inline; Wayland sem KWin sob Weston headless: background/`--dbus` exit 1, GUI `SPECTACLE_ERROR_DIALOG shown=1 start_mode= 2`; XCB auto `grab_bits=93 shutter_bits=3`; main XCB `-a` 220×175 e `-u`/TransientWithParent 285×217; labels Wayland “Select Window” vs X11 “Window Under Cursor” em teste Rust), atraso/launcher/janelas (`SPECTACLE_MAIN_DELAY start ms=300`, 19 sinais Unity Launcher, `kind=progress`; GUI viewer: títulos `[4 seconds — Spectacle] [3 seconds — Spectacle] [2 seconds — Spectacle] [1 second — Spectacle]`, `windows_minimized=1`, `hide_windows=1 remaining_ms=494`, cancel → `restore_windows=1` e `action=viewer viewer=true`; sem viewer `action=quit viewer=false`; background cancel libera launcher e sem arquivo; XCB `-d 20` → `start ms=50`; offscreen `-d 20` → `start ms=20`; teste puro 200 ms para Plasma antigo), metadados/DPR (`SPECTACLE_CAPTURE_FAKE_METADATA=1`: `present_capture` recebe `logical=100,50 sub_geometries=100,50,160,100,1 screen=HDMI-A-1` e exporta PNG 160×100 a partir de 320×200 @2x; `export_selftest` **3 novas checagens**: subgeometria fora do canvas ignorada, DPR fracionário 1.5 smooth → 48×36, DPRs mistos fracionários sem fastScale mantêm 64×48; `show_region_overlay` também propaga subgeometrias), cancelamento/erro (`SPECTACLE_MAIN_CAPTURE_CANCELED start_mode=Dbus` sem `ScreenshotFailed`; background `SPECTACLE_ERROR_MESSAGE start_mode= 1` e termina; D-Bus `ScreenshotFailed` + `SPECTACLE_ERROR_MESSAGE start_mode= 2` + `SPECTACLE_ERROR_DIALOG shown=1 start_mode= 2`; GUI `SPECTACLE_ERROR_VIEWER shown=1 inline=1`; `--nonotify` agora chega ao `ExportManager::noNotify`). Testes Rust: `kwin_mock_probe`, `capture_flow` (10: plataforma/modos/entries/logicalXY/composição DPR igual e fracionário/subgeometrias/fila/cancel), `capture_capture_xcb` (8), `capture-kwin` (6), `capture_mode_model` labels; workspace **482 testes**. Regressões: pages **161/0**, export **150/0**, annotation **72/0**, ocr **63/0**, settings **27/0**, i18n **28/0**, sys **7/0**, overlay **84/0**, models **44/0**, selection **32/0**, geometry **33/0**, main probe, KWin live e CLI/IPC verdes; fmt/clippy limpos. Matriz **495/495**; QA em desktop Wayland/X11 físico multi-monitor, Flatpak real, CI com tag de release e cutover final permanecem fora da matriz.
> **Evidências F9.7 (QA/cutover fora da matriz):** CI real GitHub Actions em container Arch (Qt 6.12/KF6, `scripts/arch_deps.sh`, `lld`) verde — runs `52053792457`, `52058251515`, `52061301742` e `52068280737` (fmt/clippy/test `--all-targets` + audit; log `fixtures/spikes/f9-ci-github.log`); GitHub Release `v2.0.0` publicado pela tag no commit `c2fbd48` (run `52068283609` `success`; 9 assets incluindo pacote Arch `spectacle-rs-2_2.0.0-1-x86_64.pkg.tar.zst`, tarball, `.deb`, SBOM, `SHA256SUMS` e bundle Flatpak, baixados e verificados em `fixtures/spikes/f9-release-published.log`); release workflow `workflow_dispatch` em `rewrite/rust`/`main` (run `52061310559`: fmt/clippy/test, build reproduzível, tarball/`.deb`/SBOM/SHA-256, `release_probe`, `package_probe`, KWin live, KWin multi-output e `cap_probe`; log `fixtures/spikes/f9-release-github.log`); Flatpak real (`f9-flatpak-probe.log`, `flatpak_probe=ok`: `flatpak_stubs_present=0`, `flatpak_qml_imports=ok`, OCR 10 idiomas/ativo `eng`, viewer fake 320×200, bundle 97.891.648 bytes SHA-256 `8723d9a1…`); KWin Wayland virtual 2 saídas (`f9-kwin-multioutput.log`, `kwin_multioutput_probe=ok`: `screens=2`, `grab_bits=111`, AllScreens/Scaled 640×200 com `sub_geometries=0,0,320,200,1;320,0,320,200,1`, overlay em 2 telas e crop 120×80); cutover/rollback Arch real (`f9-cutover-probe.log`, `cutover_probe=ok`: `epoch=2`, `provides/conflicts/replaces spectacle`, `spectacle-rs 2:2.0.0-1` substitui C++ `1:6.8.4-1`, `/usr/bin/spectacle` Rust 2.0.0, config preservado; rollback restaura C++ 6.8.4 com mesmo SHA-256 e config); empacotamento regenerado (`f84-package-probe.log` 225 entradas, `f84-release-probe.log` SBOM 164/checksums/smoke, `f84-rollback-probe.log`). QA em hardware físico Wayland/X11 multi-monitor/DPR/áudio real e ScreenShot3 E2E permanecem bloqueados por ausência de GPU/áudio/desktop físico neste ambiente (manual/hardware).
> **Evidências F8.4:** `fixtures/spikes/f84-package-probe.log` (`packaging/install.sh` para destdir temporário: binário ELF em `bin/spectacle`, `.desktop` com 9 ações/Exec, `knotifications6/spectacle.notifyrc`, `metainfo/org.kde.spectacle.appdata.xml`, service D-Bus/systemd, docs e **58 locales `.mo`**; `--version` = `spectacle 2.0.0 (base Spectacle 6.8.80)`; `packaging/uninstall.sh` remove pelo manifesto e deixa 0 arquivos; `packaging/build_tarball.sh` gera `spectacle-rs-2.0.0-x86_64.tar.gz` + SHA-256) e `docs/CUTOVER-ROLLBACK.md` (dual-run, pacote `spectacle-rs` separado, rollback lendo o mesmo `spectaclerc`).
> **Evidências F7.11:** `fixtures/spikes/spectacle-sys-probe.log` (**`SYS_TEST_RESULT pass= 7 fail= 0`**, `scripts/sys_probe.sh` com `SPECTACLE_LOG=debug`): `session_management_restart_never` (`SYS_SESSION connected= true restart_hint= 3` = `QSessionManager::RestartNever`, conexões `commitDataRequest`/`saveStateRequest` instaladas em `spectacle_qt_create_application`), `logging_category_spectacle_debug_enabled` (categoria `spectacle`, `SPECTACLE_LOG=debug` → `debug_enabled=true`, linhas `spectacle: SPECTACLE_LOG_DEBUG/INFO/WARNING`), `logging_env_toggles_category` (off/on), `activation_token_applied_and_cleared` (`XDG_ACTIVATION_TOKEN=sys-probe-token-17` capturado, aplicado no `showEvent` e limpo; `env_after_show_empty=true`), `activation_token_absent_is_noop`, `theme_breeze_fallback_and_icons` (`fallback=breeze`, ícones `spectacle`/`camera-photo` resolvidos em `/usr/share/icons`), `no_window_icon_pixmaps` (`QApplication::windowIcon()` nulo; `AboutData.program_logo=spectacle` coberto por `about_data_matches_main_cpp_metadata` em `spectacle-cli` 50 testes); regressões pages 113/0, export 138/0, settings 26/0, ocr 63/0, i18n 27/0, main probe F8.2/F8.3/F7.10 verde; workspace **456 testes**.
> **Evidências F7.10:** `fixtures/spikes/spectacle-main-probe.log` (SYS-15: `--background -f -d 300 -o delayed.png` → `SPECTACLE_MAIN_DELAY start ms=300`, `SPECTACLE_LAUNCHER_UPDATE kind=started`/`stopped` e **16** `kind=progress` (0.0000..1.0), `SPECTACLE_MAIN_DELAY done ms=300`, PNG 320×200; `dbus-monitor` na sessão: **`unity_update_signals=19`** em `/org/kde/Spectacle` `com.canonical.Unity.LauncherEntry.Update`, `unity_visible_false=2`, `visible_true=1`, `progress_max=1`; SYS-22: gravação fake via gdbus → `SPECTACLE_MAIN_KEEPALIVE active=true kinds=recording`, `SPECTACLE_MAIN_PROBE result=timeout ... recording=screen keepalive=recording`; `export_probe`/`ocr_probe` mantêm os testes de `QEventLoopLocker` para notificações/OCR), `crates/spectacle-app` (**16 testes**: `launcher::tests` 4 — zero delay/advance/finish/cancel/restart; `keepalive::tests` 1; `AppActor` +2 — keepalive de gravação/notificação/OCR e `should_exit`, sequência Unity do delay); workspace **456 testes**.
> **Evidências F7.9:** `fixtures/spikes/spectacle-i18n-probe.log` (`scripts/i18n_probe.sh` compila **58/58** `.po`→`.mo` e executa `i18n_probe` em pt_BR com `SPECTACLE_LOCALE_DIR`; `I18N_LANGUAGES count= 59`; `I18N_TEST_RESULT pass= 27 fail= 0`: `available_languages_58`, `rust_translate_new_f7_strings`, `plural_and_context_translations`, `native_text_rendering_enabled`, `window_title_preset_translated`, `qml_dialog_pt_BR_texts`, `locale_decimal_seconds_pt_BR`, `locale_date_token_pt_BR`, `rust_options_menu_pt_BR`, `rust_help_submenu_pt_BR`, `shortcut_labels_pt_BR`, `capture_mode_menu_pt_BR`, `recording_mode_menu_pt_BR`, `recording_notification_pt_BR`, `recording_finishing_notification_pt_BR`, `screenshot_notification_pt_BR`, `ocr_notification_pt_BR`, `export_error_pt_BR`, `rtl_layout_mirroring`, `accessibility_tool_button_role_name`, `accessibility_inline_message_alert`, `accessibility_dialog_root_focus`, `text_metrics_and_scalable_button_sizes`, `theme_dark_palette_applied`, `theme_breeze_icons_available`, `runtime_language_switch_reloads_texts`; `msgattrib --untranslated` = 0 em `pt_BR.po` e `en.po`), `fixtures/spikes/spectacle-qt-pages.log` (**113/0**), `export_probe` (**138/0**), `settings_probe` (**26/0**), `ocr_probe` (**63/0**) e `spectacle-main-probe.log` (F8.2/F8.3 verdes); workspace **448 testes**.\n> **Evidências F7.8:** `fixtures/spikes/spectacle-qt-pages.log` (**113/0**: `menu_popup_anchor_position`, `menu_popup_overflow_repositions`, `menu_popup_closes_on_outside_click`, `menu_popup_wayland_props`, `menu_screenshot_mode_shortcuts`/`menu_screenshot_mode_trigger_saves_capture_mode` + `SCREENSHOT_MODE_MENU_ACTION takeNewScreenshot(mode=ActiveWindow)`/`SPECTACLE_CAPTURE_REQUEST mode=4`, `menu_recording_mode_shortcuts`/`menu_recording_mode_trigger_starts_recording` + `SPECTACLE_RECORDING_MENU_START ... state= 1`, `text_context_menu_actions`/`menu_selection_state`/`copy`/`delete`/`readonly`), `fixtures/spikes/spectacle-qt-export.log` (**138/0**: `error_message_gui_dialog`, `error_message_dbus_dialog`, `error_message_background_stderr_only` com logs `SPECTACLE_ERROR_MESSAGE`/`SPECTACLE_ERROR_DIALOG`), `fixtures/spikes/spectacle-main-probe.log` (regressão F8.2/F8.3 verde), testes Rust `shortcuts_bridge` (2), `qml_tooltips` (3), `capture_flow::pending_capture_queue_roundtrip` e `capture_mode_model`/`menus` atualizados; workspace **447 testes**.\n> **Evidências F7.7:** `fixtures/spikes/spectacle-qt-pages.log` (**98/0** do `pages_probe`: `menu_options_tooltips_visible`, `menu_options_screenshot_tooltips`/`menu_options_recording_tooltips` (7 dicas do OptionsMenu), `menu_options_configure_and_submenu`/`menu_options_help_submenu_actions` (submenu Help com 6 ações), `menu_options_delay_spinbox`/`menu_options_delay_label`/`menu_options_delay_updates_settings` (QDoubleSpinBox 0–999, 1 casa, passo 1, "No Delay" → `Settings.captureDelay`), `menu_options_checkable_keeps_open` + `menu_options_delay_disabled_with_on_click`/`menu_options_delay_reenabled`, `menu_help_actions` (Handbook/What's This?/Report Bug…/Switch Application Language…/About Spectacle…/About KDE…), `menu_help_about_dialog` com `menu_help_dialog_transient_parent`/`menu_help_dialog_topmost`, `menu_help_switch_language_dialog`/`menu_help_switch_language_content`, `menu_help_submenu_whats_this`), `fixtures/spikes/spectacle-qt-settings-dialog.log` (**26/0** com Help → About Spectacle…), testes Rust `help_entries_cover_all_actions`/`section_and_separator_encoding` em `crates/spectacle-qt/src/menus.rs`, shim `crates/spectacle-qt/menu_shim.cpp` (QWidgetAction de delay, tooltips, submenu, reabertura em checkable), `capture_window.cpp` (`spectacle_qt_show_help_action` 1–6 com parent transiente/topmost).
> **Evidências F7.6:** `fixtures/spikes/spectacle-locales.log` (**58 `.po`** em `packaging/locales` exportados por `scripts/export_locales.sh`, todos `msgfmt --check` ok; pt_BR/en_GB com "Text Extracted"; ga/en com cabeçalho PO), `packaging/desktop/org.kde.spectacle.appdata.xml` + teste `appstream_metadata_matches_desktop_and_packaging_contract` no `spectacle-ipc` (**42 testes**), `fixtures/spikes/spectacle-config-crate.log` (**30 testes**: +`update_info_metadata_is_preserved_across_store_save`/CFG-45), auditoria MNU com evidências existentes de `export_probe` 134/0 (`export_menu_*`, `save_as_dialog_*`, `export_video_save_as_dialog_*`, `print_*`, `purpose_*`, `open_with_*`, `open_default_screenshots_folder_invoked`) e `annotation_probe` 71/0/F6 (`color_dialog_*`, `font_dialog_*` para MNU-22/23), `docs/F7-STATUS.md`.
> **Evidências F7.5:** `fixtures/spikes/spectacle-qt-settings-dialog.log` (**26/0** do `settings_probe`: +`settings_dialog_size_limited_to_screen`, `settings_dialog_topmost_follows_parent` (SET-03), `general_wayland_hides_focus_window_option` (SET-08), botões Browse/FolderDialog de imagem/vídeo (SET-16/24), títulos `Kirigami.Heading` nível 2 (SET-31)), `fixtures/spikes/spectacle-cli-crate.log` (**51 testes**: `wayland_without_kwin_guard_matches_main_cpp`/SYS-20), `fixtures/spikes/spectacle-config-crate.log` (**29 testes**: 32 campos/defaults, XDG, 5 migrações `kconf_update`, preservação de desconhecidos, escrita atômica 0600, arquivo ausente/inválido, `update_info`/ordem de `spectacle.upd` — CFG-01..44; CFG-45 parcial), `docs/F7-STATUS.md`.
> **Evidências F7.4:** `fixtures/spikes/spectacle-qt-settings-dialog.log` (**23/0** do `settings_probe` offscreen: 4 páginas General/Image Saving/Video Saving/Shortcuts com botões OK/Cancel/Apply/Defaults/Help; General com combos/checkboxes/OCR, Apply/Habilitado, Cancel restaura snapshot, Defaults/Apply; Image com formatos/qualidade condicional/preview/auto-extensão `.webp`/tabela de placeholders expandir e inserir `<yyyy>`/Cancel restaura; Video com VideoFormatModel/preview/auto-extensão `.mp4`/`.gif`/Cancel; Shortcuts com 10 ações internas, edição, Apply/Cancel/Defaults e input inválido rejeitado; Options → Configure Spectacle… abre o SettingsDialog; Help → About Spectacle abre diálogo; sem ReferenceError/TypeError), `fixtures/spikes/spectacle-ipc-crate.log` (**41 testes** do `spectacle-ipc`: `ShortcutEditor` edição/cancel/defaults/apply e roundtrip de listas de teclas), `fixtures/spikes/spectacle-qt-ocr.log` (**63/0**, regressão do probe OCR abrindo o novo SettingsDialog na página General), `fixtures/spikes/spectacle-qt-pages.log` (**78/0**, regressão), `docs/F7-STATUS.md`.
> **Evidências F7.3:** `crates/spectacle-ipc/src/packaging.rs`/`unity.rs` (**38 testes** do crate `spectacle-ipc`: parser do `spectacle.notifyrc` copiado para `packaging/desktop/` com 5 eventos/nomes/comentários/Action=Popup e traduções pt_BR; helpers Unity Launcher reset/started/progress/stopped e emissão real do sinal `com.canonical.Unity.LauncherEntry.Update` verificada em `fixtures/spikes/spectacle-ipc-probe.log` **18/0**), `crates/spectacle-cli/src/help.rs` (**50 testes**: AboutData com nome/versão/descrição/autores/domínio/logo/licença), `fixtures/spikes/spectacle-qt-export.log` (**134/0** do `export_probe`: ações `Open`/`Annotate` da notificação `newScreenshotSaved`, `Annotate` → `--new-instance --edit-existing <arquivo>` via seam fake sem daemon, `Open` chama URL salva, recording só tem `Open`, CopyImage sem ações; notificação OCR `ocrTextExtracted` já coberta em `fixtures/spikes/spectacle-qt-ocr.log` 63/0), `docs/F7-STATUS.md`.
> **Evidências F7.2:** `fixtures/spikes/spectacle-ipc-crate.log` (**33 testes** do crate puro `spectacle-ipc`: TriBool/-1/0/1 e resolução contra settings, `SpectacleIface`/`SpectacleObject` com introspecção XML idêntica ao adaptador C++ + `StartAgent`, fila `EventQueue`, `KDBusService`/FDO, `--new-instance` sem tocar no barramento, catálogo `ShortcutActions` com 10 ações/defaults/rótulos Wayland-X11/efeitos de `activateAction`, `KeySequence` no wire `a(ai)` de 4 ints, flags 0/8, actionId `[org.kde.spectacle.desktop, ação, spectacle, rótulo]`, parser dos assets `.desktop.cmake`/service/systemd com 9 Desktop Actions e `Exec`/`X-KDE-Shortcuts` conferidos), `fixtures/spikes/spectacle-ipc-probe.log` (**17/0** do `ipc_probe` sob `dbus-run-session`: nomes único/público, introspecção em `/` e `/MainApplication`, 9 métodos + `StartAgent` sem corpo de resposta e comandos enfileirados, resolução tri-state, 4 sinais com nome/argumento, segunda instância encaminhando `CommandLine` com argumentos/working dir/exit status, `--new-instance` independente, FDO `Activate`/`ActivateAction` (9 Desktop Actions + `av`)/`Open`, e cliente `KGlobalAccel` contra serviço fake zbus com tráfego/ordem/flags/actionId/wire/chaves vazias/leituras/rótulo Wayland/sinais `pressed`→efeitos), `fixtures/spikes/kglobalaccel-cpp-oracle.log` (tráfego `dbus-monitor` do probe C++ KF6 com `KActionCollection` + `KGlobalAccel::setGlobalShortcut` que originou actionId/wire/flags) e `docs/F7-STATUS.md`.
> **Evidências F6.5:** `fixtures/spikes/spectacle-qt-annotation.log` (**71/0** do `annotation_probe`, +16 checagens com eventos reais QTest/Qt6Test em `QQuickView`: `f65_line_realdrag_draws_and_exports`, `f65_line_shift_snaps_45`, `f65_arrow_shift_snaps_45`, `f65_highlighter_draws_translucent_stroke`, `f65_rectangle_shift_square_and_ctrl_center` (normal/Shift quadrado/Ctrl centro), `f65_ellipse_fill_shift_square_and_ctrl_center` (preenchimento/centro/canto vazio + modificadores), `f65_pixelate_strength_changes_and_undo_restores` e `f65_blur_strength_changes_and_undo_restores` (Strength 0.8 altera pixels e undo restaura 0), `f65_number_stamp_starts_at_1_and_increments` (stamp 1→2 com Number/Font/Shadow/Fill), `f65_text_inline_editing_delete_commit_and_context_menu` (digitação inline em texto plano, Backspace/Home+Delete apagam caractere, Delete com texto vazio remove o item, commit por timer, cor azul renderizada, menu de contexto com Undo/Redo/Cut/Copy/Paste/Delete/Select All), `f65_crop_tool_box_overlay_handles_resize_clear_and_accept` e `f65_crop_tool_double_click_accepts` (caixa por arraste 200x150, 4 overlays 0.5, 8 alças, resize pela alça BR, botão direito/Esc limpam, Enter e duplo clique recortam com undo/redo do canvas), `f65_select_handles_hover_move_resize_and_delete_keys` (8 alças, HoverOutline + hoveredMousePath, mover +40,+20, redimensionar +25,+15, Delete e Backspace via `AnnotationEditor.qml` removem itens), `f65_zoom_steps_clamp_spin_ctrl_wheel_pinch_none_and_scroll` (fit ao abrir, min=min(fit,1)/max=max(min,8), passos 0.25/0.5/1, clamp min/max, spinbox passo 25 + valueModified, Ctrl+wheel, PinchHandler, None→Flickable interativo, 2 scrollbars, roda rola contentY), `f65_outside_annotating_drag_starts_drag_without_editing` (clique não edita, arrastar incrementa dragCount, escala fit) e `f65_viewer_annotation_items_available`) e `fixtures/spikes/spectacle-qt-overlay.log` (**50/0** do `overlay_probe`, +1 `overlay_crop_button_maps_to_none_tool`: botão Crop no overlay fullscreen vira NoTool); regressões OCR 63/0, Export 130/0, Pages 78/0, Selection 32/0, Geometry 33/0, Models 44/0, Settings golden; **337 testes** no workspace; `cargo fmt --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos; sem `TypeError`/`ReferenceError`; `docs/F6-STATUS.md`.
> **Evidências F6.4:** `fixtures/spikes/spectacle-config-crate.log` (**29 testes** do crate `spectacle-config`, +1 de `save_preserves_annotations_written_externally_by_kconfig`: o save do `SettingsStore` preserva o grupo `[Annotations]` gravado pelo KConfig/AnnotationConfig), `fixtures/spikes/spectacle-qt-annotation.log` (**55/0** do `annotation_probe`: `editExistingImage`/`editExistingUrl` abrindo arquivo existente no viewer em modo anotação com título `existing-photo.png` e rejeitando arquivo inexistente, `setCaptureImage` limpando a URL de edição (ANN-02/ANN-40), aceite de região não-OCR no overlay recortando `640x400→200x150` com `logicalXY=50,60` e anotação vermelha do documento compartilhado preservada no arquivo exportado, viewer com título `Unsaved*` e ações `Save` sem `CopyImage` (ANN-05/ANN-37), Freehand real com pixel/undo/redo (ANN-09), e `[Annotations]` gravado no `spectaclerc` via `AnnotationConfig` (`freehandStrokeWidth=37`, cores/largura, `rectangleShadow=false`, `blurStrength=0.5`), preservado após `Settings.saveNow()` e lido por processo novo (`SPECTACLE_ANNOTATION_SESSION_CHECK`, ANN-38)) e `fixtures/spikes/spectacle-qt-ocr.log` (**63/0** do `ocr_probe`: notificação com texto tem ação "Open in Text Editor", `ocr_notification_has_open_text_editor_action`; ativar a ação grava `spectacle_ocr_20260102_030406.txt` com o texto reconhecido, incrementa o launch KIO, define URL/deleteTemporaryFile/startup id e remove o temp, `ocr_open_in_text_editor_action_creates_temp_and_launches_kio`; notificação sem texto não tem ação e ativar é no-op, `ocr_notification_without_text_has_no_action`; ativação exercitada com fake text editor offscreen — editor externo real não observável na VPS, OCR-17); regressões Overlay 49/0, Export 130/0, Pages 78/0, Selection 32/0, Geometry 33/0, Models 44/0, Settings golden; **337 testes** no workspace; `cargo fmt --check` e `cargo clippy --workspace --all-targets -- -D warnings` limpos; sem `TypeError`/`ReferenceError`; `docs/F6-STATUS.md`.
> **Evidências F6.3:** `fixtures/spikes/spectacle-ocr-crate.log` (**70 testes** do crate puro `spectacle-ocr`, +18 de `selector::LanguageSelector`: 1–4 idiomas, desabilitação dos não marcados no limite, 5º/último desmarca o último excedente, desmarcar o último restaura o padrão `eng`/primeiro, Processing bloqueia/desabilita, `hasChanges`/`isDefault`, save/update/refresh), `fixtures/spikes/spectacle-export-crate.log` (**39 testes** do crate `spectacle-export`, +2 de `adjust_actions_for_ocr_export`: fluxo normal remove CopyImage mantendo Save/CopyPath; `closeAfterOcr` remove Save/CopyPath/CopyImage), `fixtures/spikes/spectacle-qt-ocr.log` (**60/0** do `ocr_probe`: Preferências OCR reais/QML com seção "Text Recognition (OCR)", "Languages for OCR:" + scroll/Repeater, checkboxes com catálogo sintético de 5 idiomas (4 desabilita não marcados, desmarcar reabilita, desmarcar último restaura `eng`, Defaults, Apply habilitado com mudanças), checkbox "Close after extraction (skips auto-save)" + tooltip, persistência/Apply/Cancel via Settings/store, suspensão/retomada do config sync OCR (OCR-27), estado indisponível com mensagem + tooltip de pacotes e seletor/checkbox ocultos, Processing desabilitando idiomas/Apply; fluxo overlay→aceite automático→cropCanvas/ExportManager com imagem recortada 200x150 e logicalXY, autoExportActions normal salvando o arquivo e mantendo viewer, closeAfterOcr pulando Save/CopyPath/CopyImage, copiando texto, notificando e fechando todas as janelas) e `fixtures/spikes/spectacle-qt-annotation.log` (47/0, regressão); `docs/F6-STATUS.md`.
> **Evidências F6.2:** `fixtures/spikes/spectacle-ocr-crate.log` (**52 testes** do crate `spectacle-ocr`, +8 do modelo puro do submenu OCR: título/ícone, mensagens de indisponível/erro/inicializando/sem dados, idiomas ordenados sem `osd` e desabilitação em Processing), `fixtures/spikes/spectacle-qt-ocr.log` (**35/0** do `ocr_probe`: ExportMenu real com submenu `Extract Text by Language` vazio de mensagens quando pronto, ação de idioma disparando `startOcrExtractionWithLanguage`/OCR fake, submenu e ações desabilitados em Processing, e ação desabilitada "OCR is not available. Please install Tesseract OCR." com engine em erro), `fixtures/spikes/spectacle-qt-annotation.log` (**47/0** do `annotation_probe`: `showFontDialog`/`showColorDialog` reais via `QFontDialog`/`QColorDialog` não bloqueantes — fonte inicial/aplicação na tool e no item selecionado (Select e TextTool+TextOption, ambos tool+wrapper), normalização Regular/Normal/Book/Roman, alpha preservado desde a cor inicial e aplicado, rejeição/opção inválida sem efeito, `commitChanges` (undo) em item selecionado — além de checkboxes Stroke/Fill ligando/desligando alpha e label do botão de fonte "18pt FreeSans Bold"); `docs/F6-STATUS.md`.
> **Evidências F6.1:** `fixtures/spikes/spectacle-ocr-crate.log` (**44 testes** do crate puro `spectacle-ocr`: status/timeout, catálogo `*.traineddata` sem `osd`, mapa Tesseract→ISO (119), nomes localizados, limites 1–4, fallback/persistência, máquina de estados init/reconhecimento/idioma avulso/timeout/sync suspenso, inline messages e notificação `ocrTextExtracted`), `fixtures/spikes/spectacle-annotation-crate.log` (**33 testes** do crate puro `spectacle-annotation`: sync debounce 400 ms/`syncExportImage`, toolbar/ordem/ícones/ajuda e enums `AnnotationTool`, opções/faixas de stroke/strength/número, fontes/targets/shadow, timer de commit 250 ms e zoom fit/min/max/in/out), `fixtures/spikes/spectacle-qt-ocr.log` (**31/0** do `ocr_probe`: Tesseract real inicializando com fallback `eng`→`afr` persistido no `spectaclerc`, reconhecimento real de imagem “HELLO WORLD” com clipboard/inline/notificação `ocrTextExtracted`/event loop locker, arquivo temp `spectacle_ocr_*.txt`, fluxos fake de sucesso/vazio/erro/recuperação/idioma avulso/rejeição concorrente/timeout/worker tardio/sem screenshot/modo vídeo/engine indisponível, botão Extract Text no Viewer (visível/desabilitado em Processing/oculto em vídeo) e overlay, e `syncExportImage` antes do OCR usando imagem anotada) e `fixtures/spikes/spectacle-qt-annotation.log` (**30/0** do `annotation_probe`: toolbar real 13 ferramentas, estados Select/Undo/Redo, opções Stroke/Fill/Strength/Font/Number/Shadow por ferramenta, desenho/undo/redo no KQuickImageEditor real, debounce 400 ms sem export imediato e render após timeout, `syncExportImage` forçado/no-op, nova captura limpando anotações/base/URL de vídeo, `cropCanvas` + `logicalXY` no ExportManager e clipping de anotações); `docs/F6-STATUS.md`.
> **Evidências F5.4:** `fixtures/spikes/spectacle-qt-pages.log` (78/0: Viewer em modo vídeo/RecordingView com fixtures ffmpeg reais — WebM/MP4 `MediaPlayer`+`VideoOutput`+`AudioOutput`, duração/posição/seek, pausa ao carregar, play/pause, GIF/WebP `AnimatedImage` com toggle e sem seek, label de tempo, heading de gravação e ações Save/Save As/Copy/Copy Location/Edit/Export) e `fixtures/spikes/spectacle-qt-export.log` (130/0: `exportRecordedVideo` compondo `autoExportActions|Save` em GUI/background + notificação `recordingSaved` pelo modo, e `CaptureWindow.saveAs`/`copyLocation` em modo vídeo via `exportVideo`); `docs/F5-STATUS.md`.
> **Evidências F5.3:** `fixtures/spikes/spectacle-qt-export.log` (126/0 do `export_probe`: KPipeWire shim disponível/máscara de encoders, runtime `RecordingController` integrado ao `SpectacleCore`/`VideoPlatform` com transporte fake — Recording/Rendering/Finished, tempo, notificações `recordingStarted`/`recordingSaveInProgress`, bandeja, `RecordingSaved` → `exportVideo`, e `tempVideoUrl`/`exportVideo` local/Save As/CopyPath/erros); `docs/F5-STATUS.md`.
> **Evidências F5.2:** `fixtures/spikes/spectacle-record-kwin-crate.log` (42 testes do crate `spectacle-record-kwin`: queryWindowInfo/parse/seleção, protocolo Wayland v3–v5, fila de start, mapeamento de estado do recorder, região/budget, saída), `fixtures/spikes/spectacle-record-kwin-probe.log` (caminho real zbus em sessão privada + handshake Wayland real contra Weston headless) e `fixtures/spikes/spectacle-qt-models.log` (44/0 com `VideoFormatModel` QML); `docs/F5-STATUS.md`.
> **Evidências F5.1:** `fixtures/spikes/spectacle-record-crate.log` (38 testes do crate puro `spectacle-record`: estados/clock, modos, formatos/encoders/áudio, frame budget e tempo), `fixtures/spikes/spectacle-qt-export.log` (108/0 do `export_probe`, incluindo `notification_recording_via_export_manager` e `notification_recording_invalid_mode_rejected`) e `docs/F5-STATUS.md`.
> **Evidências F4:** `fixtures/spikes/spectacle-export-crate.log` (37 testes do crate `spectacle-export` + 40 do domínio), `fixtures/spikes/spectacle-qt-export.log` (108/0 do `export_probe` com F5.1: shim QImageWriter/scale, Save/SaveAs/CopyImage/CopyPath, diálogo, clipboard/KSystemClipboard assíncrono, tempSave, KIO remoto List/Mkpath/FileCopy, KRecentDocument, abrir pasta padrão, mensagens inline de salvar/copiar/erro, PostScreenshotCopyLocation, notificações KNotification/background/DBus/noNotify, variantes Pictures/Screenshots/Vídeos/Screencasts/custom/CopyPath e recordingSaved, notificador recordingSaved via ExportManager, QEventLoopLocker/250 ms, quitAfterSaveCopyExport, impressão QPrinter/QPrintDialog/pdf/preview, abrir em apps via KService/ApplicationLauncherJob e KOpenWithDialog offscreen, Purpose Share/tempSave/MIME/erro inline, DnD imagem/vídeo com URL/suggested/miniatura, QR via PrisonScanner com texto/linkificação/cópia e binário/octet-stream, bridge autoExportActions, copyToClipboard/highlight, slots do contextWindow) e `docs/F4-STATUS.md`.

## CLI — linha de comando

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| CLI-01 | `-f`, `--fullscreen`: captura toda a área de trabalho (padrão em background) | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-02 | `--scaled` (só com `-f`): todas as telas escaladas; aviso se usado sozinho | CommandLineOptions.h; SpectacleCore.cpp | clap + AppActor + CaptureBackend | [x] |
| CLI-03 | `-m`, `--current`: monitor atual | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-04 | `-a`, `--activewindow`: janela ativa | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-05 | `-u`, `--windowundercursor`: janela sob cursor incluindo pais de pop-ups | CommandLineOptions.h | clap + AppActor + CaptureBackend | [x] |
| CLI-06 | `-r`, `--region`: região retangular | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-07 | `-R`, `--record <mode>`: `r`/region, `s`/screen, `w`/window; inválido → aviso e saída; define videoMode | CommandLineOptions.h; SpectacleCore.cpp | clap + AppActor + RecordBackend | [x] |
| CLI-08 | `-l`, `--launchonly`: abre GUI sem capturar | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-09 | `-g`, `--gui`: força modo GUI (sobrepõe `-b`/`-s`) | CommandLineOptions.h; SpectacleCore.cpp | clap + AppActor | [x] |
| CLI-10 | `-b`, `--background`: captura e sai sem GUI | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-11 | `-s`, `--dbus`: modo de ativação D-Bus (sem GUI) | CommandLineOptions.h | clap + AppActor | [x] |
| CLI-12 | `-n`, `--nonotify`: em background não notifica; espera 250 ms se copiar imagem | CommandLineOptions.h; SpectacleCore.cpp | AppActor + Notifier | [x] |
| CLI-13 | `-o`, `--output <fileName>`: salva no arquivo (background); em vídeo, saída se extensão de vídeo válida | CommandLineOptions.h; SpectacleCore.cpp | AppActor + Export | [x] |
| CLI-14 | `-d`, `--delay <delayMsec>`: atraso em ms; valor inválido → 0; invalida com `-w` | CommandLineOptions.h; SpectacleCore.cpp | clap + AppActor | [x] |
| CLI-15 | `-c`, `--copy-image`: em background copia imagem (a menos que `-o` também) | CommandLineOptions.h; SpectacleCore.cpp | AppActor + Export | [x] |
| CLI-16 | `-C`, `--copy-path`: em background copia caminho do arquivo | CommandLineOptions.h | AppActor + Export | [x] |
| CLI-17 | `-w`, `--onclick`: espera clique; invalida delay; só onde OnClick suportado | CommandLineOptions.h; SpectacleCore.cpp | AppActor + CaptureBackend | [x] |
| CLI-18 | `-i`, `--new-instance`: nova instância GUI sem D-Bus | CommandLineOptions.h; Main.cpp | AppActor + IPC | [x] |
| CLI-19 | `-p`, `--pointer`: inclui ponteiro (background/gravação) | CommandLineOptions.h | AppActor | [x] |
| CLI-20 | `-e`, `--no-decoration`: exclui decorações | CommandLineOptions.h | AppActor | [x] |
| CLI-21 | `-S`, `--no-shadow`: exclui sombra | CommandLineOptions.h | AppActor | [x] |
| CLI-22 | `-E`, `--edit-existing <arquivo>`: abre imagem existente em anotação; inexistente → ignora e segue fluxo normal | CommandLineOptions.h; SpectacleCore.cpp | AppActor + AnnotationBridge | [x] |
| CLI-23 | `-k`, `--release-capture`: aceita seleção ao soltar o botão | CommandLineOptions.h; SelectionEditor | clap + SelectionEditor | [x] |
| CLI-24 | Legado 6.8.4: `-t`, `--transientonly` aceito como alias depreciado por uma versão (ADR-0012) | `spectacle --help` 6.8.4 | clap (alias oculto) + aviso | [x] |
| CLI-25 | `-h/--help`, `--help-all` com todas as opções e textos auxiliares; código 0 | Main.cpp; QCommandLineParser | clap help (comparado ao oráculo) | [x] |
| CLI-26 | `-v/--version`: versão do app e bibliotecas (KAboutData) | Main.cpp | clap + AboutData | [x] |
| CLI-27 | `--author`, `--license`: informações legais/autor | Main.cpp (KAboutData) | clap + AboutData | [x] |
| CLI-28 | `--desktopfile <nome>`: arquivo desktop para integração/atalhos | Main.cpp (KAboutData) | clap + IPC/plataforma | [x] |
| CLI-29 | Precedência de modos: `-g`/`-l`/`-E` forçam GUI; Background tem precedência sobre DBus | SpectacleCore::activate | AppActor::resolve_start_mode | [x] |
| CLI-30 | Defaults por modo (background ignora settings de delay/ponteiro/decoração/sombra; GUI/DBus usam settings + flags) | SpectacleCore::activate | AppActor | [x] |
| CLI-31 | Argumentos inválidos/valores ausentes: mensagem, código de saída e efeito equivalentes | QCommandLineParser; SpectacleCore.cpp | clap + AppActor | [x] |
| CLI-32 | Variáveis de teste `SPECTACLE_IMAGE_PLATFORM` / `SPECTACLE_VIDEO_PLATFORM` (nomes de backend) | PlatformLoader.cpp | PlatformLoader Rust | [x] |

## DB — D-Bus, instância única e ativação

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| DB-01 | Serviço `org.kde.Spectacle` no objeto `/`, interface `org.kde.Spectacle` | Main.cpp; SpectacleDBusAdapter.h | zbus service em `spectacle-ipc` | [x] |
| DB-02 | Método `FullScreen(includeMousePointer)` (`-1` usa setting) | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-03 | Método `CurrentScreen(includeMousePointer)` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-04 | Método `ActiveWindow(includeWindowDecorations, includeMousePointer, includeWindowShadow)` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-05 | Método `WindowUnderCursor(includeWindowDecorations, includeMousePointer, includeWindowShadow)` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-06 | Método `RectangularRegion(includeMousePointer)` (sem decoração/sombra) | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-07 | Método `RecordRegion(includeMousePointer)` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-08 | Método `RecordScreen(includeMousePointer)` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-09 | Método `RecordWindow(includeMousePointer)` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-10 | Método `OpenWithoutScreenshot()` | SpectacleDBusAdapter.cpp | zbus + AppActor | [x] |
| DB-11 | `StartAgent()` presente no XML (sem slot no adaptador): decisão ADR-0013 implementada e testada | dbus/org.kde.Spectacle.xml | zbus + ADR-0013 | [x] |
| DB-12 | Sinal `ScreenshotTaken(fileName)` | Main.cpp; SpectacleDBusAdapter | zbus signal | [x] |
| DB-13 | Sinal `ScreenshotFailed(message)` | Main.cpp; SpectacleDBusAdapter | zbus signal | [x] |
| DB-14 | Sinal `RecordingTaken(fileName)` | Main.cpp; SpectacleDBusAdapter | zbus signal | [x] |
| DB-15 | Sinal `RecordingFailed(message)` | Main.cpp; SpectacleDBusAdapter | zbus signal | [x] |
| DB-16 | Instância única: registra nome, encaminha `activate(arguments, workingDirectory)` à instância existente | Main.cpp (KDBusService::Unique) | zbus request_name + activation | [x] |
| DB-17 | `activateActionRequested`: encaminha ação global (record/captura) para a instância existente | Main.cpp; SpectacleCore::activateAction | AppActor + KGlobalAccel | [x] |
| DB-18 | `--new-instance` não registra no D-Bus e cria processo independente | Main.cpp | AppActor | [x] |
| DB-19 | 9 Desktop Actions no `.desktop` com `Exec` corretos (`-f`, `-m`, `-a`, `-r`, `-u`, `-R region`, `-R screen`, `-R window`, `-l`) | desktop/org.kde.spectacle.desktop.cmake | packaging + AppActor | [x] |
| DB-20 | `DBusActivatable=true`, `X-DBUS-StartupType=Unique`, `X-DBUS-ServiceName=org.kde.Spectacle` e service file | .desktop; dbus/app-org.kde.spectacle.service.in | packaging | [x] |
| DB-21 | Métodos D-Bus `Q_NOREPLY` (sem retorno) e argumentos `int` aceitando -1/0/1 | SpectacleDBusAdapter.h/.cpp | zbus interface | [x] |

## CAP — Captura de imagem

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| CAP-01 | Seleção de backend: override por env → KWin ScreenShot3 → XCB se X11 real → Null | PlatformLoader.cpp | PlatformLoader Rust | [x] |
| CAP-02 | Null: falha amigável; Wayland sem KWin bloqueia com erro (KMessageBox em GUI; código 1 em background/DBus) | PlatformNull.cpp; Main.cpp | AppActor + NullBackend | [x] |
| CAP-03 | KWin: detecção por `org.kde.KWin.ScreenShot3` registrado | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-04 | KWin: `AllScreens` via CaptureWorkspace (ou meta CaptureScreen para capturável) | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-05 | KWin: `CaptureScreen(nome, flags)` por tela | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-06 | KWin: `ActiveWindow` via CaptureActiveWindow | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-07 | KWin: `CurrentScreen` via CaptureActiveScreen | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-08 | KWin: `CaptureArea(x,y,w,h,flags)` | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-09 | KWin: `WindowUnderCursor` via CaptureInteractive(Window, flags) com timeout 60 s | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-10 | KWin: flags IncludeCursor(1), IncludeDecoration(2), NativeSize(4), IncludeShadow(8); NativeSize sempre salvo AllScreensScaled | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-11 | KWin: timeout 4 s (métodos normais), cancelamento `Error.Cancelled`, outros erros anexados à mensagem | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-12 | KWin: leitura de fd via mmap, validação de width/height/stride/format, munmap assíncrono | ImagePlatformKWin.cpp | capture-kwin | [x] |
| CAP-13 | KWin: DPR (`scale`), `logicalXY` pela tela, `windowTitle` (caption), `screen` nos metadados | ImagePlatformKWin.cpp; ImageMetaData.h | domain + capture-kwin | [x] |
| CAP-14 | KWin multi-monitor: DPRs iguais → compõe com DPR máximo | ImagePlatformKWin.cpp (combinedImage) | capture-kwin | [x] |
| CAP-15 | KWin multi-monitor: DPRs fracionários → canvas `ceil(maxDpr)`, transparente, Posição lógica × DPR, `subGeometryList` | ImagePlatformKWin.cpp; ImageMetaData.h | capture-kwin | [x] |
| CAP-16 | Fallback ScreenShot2 (KWin 6.8.4 sem ScreenShot3): mesmos modos possíveis, com diferenças documentadas | KWin 6.8.4 instalado (oráculo) | capture-kwin (feature detect) | [x] |
| CAP-17 | XCB: `AllScreens` (root) | ImagePlatformXcb.cpp | capture-xcb | [x] |
| CAP-18 | XCB: `CurrentScreen` (só anunciado com > 1 tela; tela sob cursor) | ImagePlatformXcb.cpp | capture-xcb | [x] |
| CAP-19 | XCB: `ActiveWindow` via EWMH `_NET_ACTIVE_WINDOW` | ImagePlatformXcb.cpp | capture-xcb | [x] |
| CAP-20 | XCB: `WindowUnderCursor` e `TransientWithParent` (popup + pai) | ImagePlatformXcb.cpp | capture-xcb | [x] |
| CAP-21 | XCB: decorações/geometria da janela (incluir/excluir) | ImagePlatformXcb.cpp | capture-xcb | [x] |
| CAP-22 | XCB: composição do cursor via XFixes (quando includePointer) | ImagePlatformXcb.cpp | capture-xcb (xfixes) | [x] |
| CAP-23 | XCB: sombra aproximada (blur 20 px, offset 0, margem 40 px) | ImagePlatformXcb.cpp | capture-xcb (imageproc) | [x] |
| CAP-24 | XCB: captura por clique (grab de ponteiro, cursor de mira; botão 1 captura; 2/3/4/5 cancela/rearma) | ImagePlatformXcb.cpp | capture-xcb (x11rb) | [x] |
| CAP-25 | XCB: conversão de imagens nativas (profundidades 1/16/24/30 bits etc.) | ImagePlatformXcb.cpp | capture-xcb | [x] |
| CAP-26 | Modos anunciados por backend (KWin e XCB) e modos de shutter (XCB Immediate+OnClick; KWin apenas Immediate) | ImagePlatformKWin.cpp; ImagePlatformXcb.cpp | CaptureBackend | [x] |
| CAP-27 | Resolução de modo: fallback de modo não suportado para `AllScreens`; `CurrentScreen` só com suporte; labels "Select Window" (Wayland) vs "Window Under Cursor" (X11) | SpectacleCore::toGrabMode; CaptureModeModel.cpp | AppActor + CaptureModeModel | [x] |
| CAP-28 | Captura atrasada: animação de 1 ms com duração do timeout, título "N seconds", progresso, cancelamento | SpectacleCore.cpp; SpectacleWindow.cpp | AppActor + WindowHost | [x] |
| CAP-29 | Unity Launcher: `progress-visible` e `progress` durante atraso; reset ao parar/iniciar | SpectacleCore.cpp | LauncherProgress (zbus) | [x] |
| CAP-30 | Em atraso: esconde janelas aos ≤ 500 ms do fim, minimiza sem animação, restaura se cancelar | SpectacleCore.cpp; SpectacleWindow.cpp | AppActor + WindowHost | [x] |
| CAP-31 | X11: atrasos mínimos de 50 ms (XCB) / 200 ms (Plasma antigo com compositing) | SpectacleCore.cpp | AppActor | [x] |
| CAP-32 | Metadados de imagem propagados até exportação (`windowTitle`, `screen`, `logicalX/Y`, `subGeometryList`, DPR) | ImageMetaData.h | domain + export | [x] |
| CAP-33 | `scaledImageFromSubGeometry`: reescala para o maior DPR que intersecta o recorte (fast/smooth conforme regra) | ExportManager.cpp | domain/export | [x] |
| CAP-34 | `AllScreensScaled`: modo suportado quando backend anunciar / CLI `-f --scaled` | ImagePlatformKWin/Xcb.cpp | capture backends | [x] |
| CAP-35 | Cancelamento de captura: em background/DBus encerra; em GUI retorna ao viewer se havia; sem viewer encerra | SpectacleCore.cpp | AppActor | [x] |
| CAP-36 | Erro de captura: mensagem + sinal D-Bus em DBus; background notifica/termina; GUI mostra mensagem inline no viewer | SpectacleCore.cpp | AppActor + Notifier + InlineMessages | [x] |

## OVL — Overlay de região e seleção

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| OVL-01 | Uma CaptureWindow fullscreen por tela (excluding telas fora da imagem quando há recorte), frameless, sem sombra, `MaximizeUsingFullscreenGeometryHint`, `xdg_toplevel` = `region-editor` | CaptureWindow.cpp; SpectacleCore.cpp | WindowHost + QML | [x] |
| OVL-02 | `allExposed` dispara `SelectionEditor.reset()` (DPRs corretos no Wayland) | CaptureWindow.cpp; SpectacleCore.cpp | WindowHost + SelectionEditor | [x] |
| OVL-03 | Máscaras de escurecimento: 0,25 sem seleção; 0,5 com seleção; preto ou branco conforme `useLightMaskColor` | CaptureOverlay.qml | SelectionEditor + QML | [x] |
| OVL-04 | Retângulo tracejado (`DashedOutline`) com cor de destaque/ativa e arredondamento por DPR | CaptureOverlay.qml; DashedOutline.qml | SelectionEditor + QML | [x] |
| OVL-05 | 8 alças de seleção (cantos e bordas) visíveis quando não arrastando e dentro da tela | CaptureOverlay.qml; Handle.qml | SelectionEditor + QML | [x] |
| OVL-06 | Alça: raio 9 px mouse / 12 px toque; espaçamento mínimo 20 px entre alças; mínimo para drag 4×raio+2×20 | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-07 | Mouse fora da seleção: inicia nova seleção arrastando em qualquer direção | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-08 | Mouse dentro da seleção: move, limitado a `screensRect` | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-09 | Mouse nas alças: redimensiona (cantos mantêm canto oposto; lados mantêm o outro eixo) | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-10 | Botão direito: limpa a seleção | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-11 | Duplo clique esquerdo dentro (ou seleção vazia): aceita | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-12 | Enter/Return: aceita | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-13 | Setas: move seleção (15 px lógicos; Shift = 1 pixel físico); Alt+setas redimensiona; Shift liga lupa | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-14 | `useReleaseToCapture` / `-k`: soltar botão esquerdo fora da seleção aceita | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-15 | Seleção vazia + aceitar: usa a união de todas as telas (`screensRect`) | SelectionEditor.cpp | SelectionEditor Rust | [x] |
| OVL-16 | Memória da seleção: `Never`, `Always` (persiste `selectionRect`), `UntilClosed` (padrão) | SelectionEditor.cpp; Settings | SelectionEditor + Config | [x] |
| OVL-17 | Lupa: modos Never / Always / Shift; segue mouse fora ou alça/borda; posicionada dentro de `screensRect` | SelectionEditor.cpp; CaptureOverlay.qml; Magnifier.qml | SelectionEditor + QML | [x] |
| OVL-18 | Rótulo de tamanho (`rawSelectionSize`: largura×altura em pixels físicos conforme DPR/região) | CaptureOverlay.qml; SizeLabel.qml | SelectionEditor + QML | [x] |
| OVL-19 | Dica "Click and drag to make a selection." quando não há seleção e o cursor está sobre área vazia | CaptureOverlay.qml | QML | [x] |
| OVL-20 | Dica do Crop ("Click and drag... Double click... Right click...") no viewer quando CropTool está inativo/sem foco | ScreenshotView.qml | QML | [x] |
| OVL-21 | Barra principal (sem seleção): tamanho + Accept/Cancel + Save/SaveAs/Copy/OCR/Export (imagem) ou Record/Cancel (vídeo) + separador + menus Nova captura/Nova gravação/Opções | CaptureOverlay.qml | QML + MenuHost | [x] |
| OVL-22 | Barra finalizadora (com seleção): mesmas ações de imagem ou Record/Cancel em vídeo | CaptureOverlay.qml | QML + MenuHost | [x] |
| OVL-23 | Barra de anotações no overlay (13 botões; Crop substituído por None em captura fullscreen) | CaptureOverlay.qml; AnnotationsToolBarContents.qml | QML + AnnotationBridge | [x] |
| OVL-24 | Barra de opções da ferramenta ancorada à barra de anotações | CaptureOverlay.qml; AnnotationOptionsToolBarContents.qml | QML + AnnotationBridge | [x] |
| OVL-25 | Barras flutuantes arrastáveis, com posição lembrada durante a captura; z-order ao arrastar | CaptureOverlay.qml | QML | [x] |
| OVL-26 | Barras só aparecem quando permitido (sem gravação, sem arraste/botão pressionado, mouse vazio/seleção/menu aberto) | CaptureOverlay.qml (`allowToolbars`) | SelectionEditor + QML | [x] |
| OVL-27 | Auto-posicionamento das barras: colisão com alças/outras barras, escolha da tela dominante/borda, alinhamento top/bottom | CaptureOverlay.qml | QML | [x] |
| OVL-28 | Gravação de região: overlay vira transparente para input, sempre no topo, layer overlay, âncoras todas, exclusiveZone -1, keyboard none, closeOnDismissed | SpectacleCore.cpp; CaptureOverlay.qml | AppActor + WindowHost (LayerShellQt) | [x] |
| OVL-29 | Durante gravação de região: contorno tracejado permanece, barras somem, overlay não recebe input | CaptureOverlay.qml | QML + SelectionEditor | [x] |
| OVL-30 | Ações na barra: Aceitar, Cancelar, Salvar, Salvar como, Copiar, Extrair Texto, Exportar, Gravar | CaptureWindow.cpp; CaptureOverlay.qml | AppActor + Export | [x] |
| OVL-31 | Cancelar seleção: se GUI com viewer prévio, restaura janelas/título anterior; senão encerra | SpectacleCore.cpp; SpectacleWindow.cpp | AppActor | [x] |
| OVL-32 | Atalhos na janela de captura: Save, Save As, Copy, Print; Preferences (Ctrl+Shift+,); Esc/Close/Quit e Ctrl+N/Help | CaptureWindow.cpp; SpectacleWindow.cpp; CaptureOverlay.qml | WindowHost + QML | [x] |
| OVL-33 | Título `Unsaved*` durante a seleção; título anterior restaurado ao cancelar | SpectacleCore.cpp; SpectacleWindow.cpp | AppActor + WindowHost | [x] |
| OVL-34 | Sincronização de visibilidade/título entre todas as CaptureWindows (múltiplas telas) | CaptureWindow.cpp; SpectacleWindow.cpp | WindowHost | [x] |
| OVL-35 | Remoção de tela durante captura remove a CaptureWindow correspondente sem crash | SpectacleCore.cpp (`screenRemoved`) | WindowHost | [x] |
| OVL-36 | Arredondamento por DPR do contorno/labels e posições (`dprRound/dprCeil/dprFloor`) | CaptureOverlay.qml; Geometry | domain + QML | [x] |
| OVL-37 | Barras/overlay espelhados em RTL | CaptureOverlay.qml | QML | [x] |
| OVL-38 | Cursor do sistema coerente (mira/cruz, mão aberta/fechada, resize pelas alças) | SelectionEditor.cpp; CaptureOverlay.qml | SelectionEditor | [x] |
## ANN — Anotação (KQuickImageEditor 0.7 + orquestração)

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| ANN-01 | `SpectacleCore.annotationDocument` único compartilhado entre overlay, viewer e export | SpectacleCore.h/.cpp | AnnotationBridge + shim | [x] |
| ANN-02 | Nova captura: limpa anotações, define imagem base, limpa URL de edição | SpectacleCore.cpp | AppActor + AnnotationBridge | [x] |
| ANN-03 | Sync debounced: `repaintNeeded` → timer 400 ms single-shot → `renderToImage()` + `logicalXY` → ExportManager | SpectacleCore.cpp | AppActor + AnnotationBridge | [x] |
| ANN-04 | `syncExportImage()`: força render imediato se timer ativo; chamado antes de salvar/copiar/imprimir/OCR/drag | SpectacleCore.cpp; SpectacleWindow.cpp; ViewerWindow.cpp | AnnotationBridge | [x] |
| ANN-05 | Recorte no aceite da região: `cropCanvas(rect)` antes de exportar | SpectacleCore.cpp | AnnotationBridge | [x] |
| ANN-06 | Ferramenta None: sem ferramenta, permite arrastar/pan | AnnotationEditor/AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-07 | Ferramenta Crop (meta): recorte com caixa, overlay 0,5, 8 alças, criar/ajustar; só no viewer (no overlay fullscreen vira None) | ScreenshotView.qml; CropTool; AnnotationsToolBarContents | QML + KQuick | [x] |
| ANN-08 | Ferramenta Select (meta): habilita só com `undoStackDepth > 0`; 8 alças; mover/redimensionar | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-09 | Ferramenta Freehand | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-10 | Ferramenta Highlighter | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-11 | Ferramenta Line (Shift = 45°) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-12 | Ferramenta Arrow (Shift = 45°) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-13 | Ferramenta Rectangle (Shift = diagonal/quadrado; Ctrl = a partir do centro) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-14 | Ferramenta Ellipse (mesmos modificadores) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-15 | Ferramenta Pixelate (Strength) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-16 | Ferramenta Blur (Strength) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-17 | Ferramenta Text (edição inline, cursor, fonte, cor, sombra) | AnnotationEditor/TextTool; KQuick | QML + KQuick | [x] |
| ANN-18 | Ferramenta Number (stamp numerado, começa em 1, Fill/Font/Shadow/Number) | AnnotationsToolBarContents; KQuick | QML + KQuick | [x] |
| ANN-19 | Toolbar: ordem None, Crop, Select, Freehand, Highlighter, Line, Arrow, Rectangle, Ellipse, Pixelate, Blur, Text, Number; ícones e tooltips com dicas | AnnotationsToolBarContents.qml | QML | [x] |
| ANN-20 | Opções visíveis só conforme ferramenta/item: Stroke, Fill, Strength, Font, Number, Shadow | AnnotationOptionsToolBarContents.qml | QML + AnnotationBridge | [x] |
| ANN-21 | Stroke: checkbox on/off, largura 0–99 px (0 permitido com Fill), cor com alpha | AnnotationOptionsToolBarContents.qml | QML + KQuick | [x] |
| ANN-22 | Fill: checkbox on/off + cor com alpha | AnnotationOptionsToolBarContents.qml | QML + KQuick | [x] |
| ANN-23 | Strength: slider 0–1 | AnnotationOptionsToolBarContents.qml | QML + KQuick | [x] |
| ANN-24 | Font: botão mostra "Npt Família [Estilo]" e abre diálogo de fonte não modal; normaliza Regular/Normal/Book/Roman | AnnotationOptionsToolBarContents.qml; SpectacleWindow.cpp | DialogHost + KQuick | [x] |
| ANN-25 | Font Color: cor com alpha via QColorDialog | AnnotationOptionsToolBarContents.qml; SpectacleWindow.cpp | DialogHost + KQuick | [x] |
| ANN-26 | Number: spin −99…max(999, número+1), passo 1 | AnnotationOptionsToolBarContents.qml | QML + KQuick | [x] |
| ANN-27 | Shadow: checkbox (texto sincroniza ferramenta + item quando aplicável) | AnnotationOptionsToolBarContents.qml | QML + KQuick | [x] |
| ANN-28 | Alterações em item selecionado usam opções do item e commit com timer de 250 ms | AnnotationOptionsToolBarContents.qml | AnnotationBridge | [x] |
| ANN-29 | Undo/Redo na toolbar do viewer (habilitados por profundidade; autoRepeat; ícones) e atalhos StandardKey Undo/Redo | UndoRedoGroup.qml; ViewerPage.qml; AnnotationEditor.qml | AppActor + QML/KQuick | [x] |
| ANN-30 | Delete/Backspace remove item selecionado (via AnnotationViewport) | KQuick annotationviewport.cpp | KQuick (shim) | [x] |
| ANN-31 | TextTool: texto plano, edição inline, Delete apaga caractere (ou item se vazio), commit por timer/edição, menu de contexto | KQuick TextTool.qml; TextContextMenuConnection.qml | QML/KQuick + TextContextMenu | [x] |
| ANN-32 | CropTool: Enter/duplo clique aceita; Esc/botão direito limpa; clique/arraste no fundo cria nova área; overlay 0,5; clipping em undo/redo/canvas | KQuick CropTool.qml | KQuick (shim) | [x] |
| ANN-33 | Seleção: hover outline, alças de redimensionamento, handles de mover; opções do item selecionado | KQuick AnnotationSelectionTool/HoverOutline | QML/KQuick | [x] |
| ANN-34 | Zoom no viewer: fit ao abrir; min = min(fit,1), max = max(min,8); zoomIn/zoomOut com passos 0,25/0,5/1; Ctrl+wheel e pinch; spinbox de zoom (%) passo 25 | ScreenshotView.qml; ViewerPage.qml | QML + AppActor | [x] |
| ANN-35 | Pan/scroll: ferramenta None + Flickable; barras de rolagem; roda do mouse rola; Ctrl+roda dá zoom | ScreenshotView.qml | QML | [x] |
| ANN-36 | Fora de anotação: arrastar a imagem move a janela do viewer; duplo? (clique normal não edita) | ScreenshotView.qml; ViewerWindow.cpp | WindowHost | [x] |
| ANN-37 | Editor no overlay permite anotar a região antes de aceitar (modo não-vídeo), usando o mesmo documento | CaptureOverlay.qml; AnnotationEditor.qml | QML + KQuick | [x] |
| ANN-38 | Persistência de preferências de ferramenta (largura/cor/fonte/sombra/strength) entre sessões | KQuick AnnotationConfig | KQuick config (Trilha A) | [x] |
| ANN-39 | Cores/fontes aplicadas à ferramenta quando não há seleção; ao item selecionado quando Select/Text selecionado | SpectacleWindow.cpp | AnnotationBridge | [x] |
| ANN-40 | `-E` abre imagem existente no viewer em modo anotação com título do arquivo | SpectacleCore.cpp | AppActor | [x] |

## EXP — Exportação de imagem, clipboard, arquivos, QR e impressão

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| EXP-01 | Ações `Save`, `SaveAs`, `CopyImage`, `CopyPath`, `UserAction` e máscaras `AnySave`/`AnyAction` | ExportManager.h | domain + export | [x] |
| EXP-02 | `autoExportActions` para Gui/DBus/Background (settings + flags; garante Save ou CopyImage em background/DBus) | SpectacleCore.cpp | AppActor | [x] |
| EXP-03 | Save: salva no URL atual ou gera nome automático; erro se imagem nula | ExportManager.cpp | export + AppActor | [x] |
| EXP-04 | Save As: diálogo com filtros MIME suportados, diretório inicial (último Save As → padrão), nome sugerido, sufixo padrão, filtro MIME selecionado | ExportManager.cpp | DialogHost + export | [x] |
| EXP-05 | Salvar como: Cancelar não salva e mantém estado; atualiza `lastImageSaveAsLocation` | ExportManager.cpp | AppActor | [x] |
| EXP-06 | Codificação PNG (lossless), JPEG, WebP, AVIF, JXL conforme handlers instalados | ExportManager.cpp; ImageSaveOptionsPage.cpp | export (crates de codec) | [x] |
| EXP-07 | Qualidade 0–100 (default 90) para formatos com perda; PNG compressão fixa 50 | ExportManager.cpp | export | [x] |
| EXP-08 | Formatos sem opção de qualidade (PNG/EXR/outros detectados) desabilitam controle de qualidade | ImageSaveOptionsPage.cpp | Settings page + export | [x] |
| EXP-09 | Sufixo do arquivo por MIME/extensão do URL; fallback formato preferido | ExportManager.cpp | export/domain | [x] |
| EXP-10 | Salvamento local: cria diretório, escrita atômica com QSaveFile, mensagens de erro específicas | ExportManager.cpp | export | [x] |
| EXP-11 | Salvamento remoto via KIO (ListJob/MkpathJob/FileCopyJob) e erros específicos | ExportManager.cpp | RemoteSaveService (shim KIO) | [x] |
| EXP-12 | `KRecentDocument::add(url, desktopFileName)` após salvar | ExportManager.cpp | RecentDocuments (Rust/shim) | [x] |
| EXP-13 | Atualiza `lastImageSaveLocation` ao salvar (e `lastImageSaveAsLocation` em Save As) | ExportManager.cpp | Config | [x] |
| EXP-14 | Diretório padrão criado se não existir | ExportManager.cpp | domain/export | [x] |
| EXP-15 | Placeholders de data/hora (todos os 32 tokens, incluindo h/hh de 12h, e UnixTime) com locale do sistema | ExportManager.cpp; ExportManager.h | domain/filename | [x] |
| EXP-16 | `<title>`: substitui `/` por `_`; vazio remove placeholder e separadores sem quebrar subpastas | ExportManager.cpp | domain/filename | [x] |
| EXP-17 | Barras duplicadas removidas; barras iniciais/finais removidas; vazio → "Screenshot"; truncamento 230 | ExportManager.cpp | domain/filename | [x] |
| EXP-18 | Numeração sequencial `<#>`… procura maior número existente no diretório/subpasta e usa próximo com padding | ExportManager.cpp | domain/filename | [x] |
| EXP-19 | Auto-incremento em colisão: `base-1.ext`, `base-2.ext`… até overflow aleatório | ExportManager.cpp | export | [x] |
| EXP-20 | Nomes automáticos padrão (Screenshot/Screencast + timestamp) e pastas padrão traduzidas uma vez | spectacle.kcfg | Config + export | [x] |
| EXP-21 | Diretório temporário `$TMPDIR/Spectacle.XXXXXX` com lockfile; limpeza assíncrona de diretórios antigos sem lock | ExportManager.cpp | TempWorkspace | [x] |
| EXP-22 | `tempSave()`: reutiliza temp existente; gera nome com template; auto-incremento entre usados; QSaveFile; permissão `ReadUser` | ExportManager.cpp | export + TempWorkspace | [x] |
| EXP-23 | Qualquer nova imagem remove o temp anterior e marca `imageSavedNotInTemp=false` | ExportManager.cpp | export | [x] |
| EXP-24 | Copiar imagem: MIME `image/<formato>`, `setImageData`, `x-kde-force-image-copy`, `application/x-kde-suggestedfilename`; bytes reaproveitados se salvo no mesmo formato | ExportManager.cpp | ClipboardService + export | [x] |
| EXP-25 | Copiar imagem: evita recopiar se clipboard já contém a mesma imagem; operação assíncrona (KSystemClipboard) | ExportManager.cpp | ClipboardService | [x] |
| EXP-26 | Copiar imagem: imagem sem compressão em `setImageData`; nome sugerido sem extensão + formato preferido | ExportManager.cpp | export | [x] |
| EXP-27 | Copiar caminho: usa URL salvo; se não salvou, usa `tempSave()` e copia caminho local | ExportManager.cpp | export + Clipboard | [x] |
| EXP-28 | `PostScreenshotCopyLocation`: após salvar, copia o caminho automaticamente mesmo sem `CopyPath` explícito | ExportManager.cpp | AppActor + export | [x] |
| EXP-29 | Copiar caminho/vídeo copia URL local ou remota | ExportManager.cpp | export | [x] |
| EXP-30 | Share (KDE Purpose): submenu só se compilado; envia `tempSave()` com MIME type; erro inline “There was a problem sharing the image: …” | ExportMenu.cpp; ViewerWindow.cpp | Purpose shim | [x] |
| EXP-31 | Notificação/inline pós-salvamento: variantes de texto para pasta padrão, Screenshots/Vídeos, outro caminho, com link `#select=arquivo` | SpectacleCore.cpp; InlineMessageModel | Notifier + InlineMessages | [x] |
| EXP-32 | Mensagens inline: salvando/copiando com spinner (delay 200 ms); sucesso temporário (10 s); erro; botões OpenContainingFolder/Copy/Close | InlineMessageList.qml; InlineMessageModel.cpp | InlineMessages + QML | [x] |
| EXP-33 | `quitAfterSaveCopyExport`: ação de usuário que salva/copia encerra (fecha janelas) | SpectacleCore.cpp; Settings | AppActor | [x] |
| EXP-34 | Modo background/DBus sem GUI: notifica e segura processo até expirar; com `-n` encerra (250 ms após copiar imagem) | SpectacleCore.cpp | AppActor + Notifier | [x] |
| EXP-35 | QR scan automático após nova captura (Gui/DBus) e ao abrir imagem existente; não em background | SpectacleCore.cpp | AppActor + QrScanner | [x] |
| EXP-36 | QR texto: mensagem inline “Code found: …” com URLs http/https/ftp/file linkificadas; conteúdo copiável | SpectacleCore.cpp; InlineMessageModel | QrScanner + InlineMessages | [x] |
| EXP-37 | QR binário: mensagem "Found QR code with binary content."; cópia como `application/octet-stream` | SpectacleCore.cpp; InlineMessageModel.cpp | QrScanner + Clipboard | [x] |
| EXP-38 | Imprimir: QPrintDialog alta resolução; imagem escalada mantendo proporção e centralizada; erro se printer não iniciar | ExportMenu.cpp; ExportManager.cpp | PrintService (shim) + export | [x] |
| EXP-39 | Arrastar e soltar imagem: sync, tempSave, QMimeData com URL + suggested filename, portal de URLs, miniatura ≤256 px, `exec(CopyAction)` | ViewerWindow.cpp | Clipboard/DnD shim + export | [x] |
| EXP-40 | Arrastar e soltar vídeo: usa vídeo atual, ícone de vídeo, suggested filename | ViewerWindow.cpp | DnD shim | [x] |
| EXP-41 | Imagem nula: erro "Cannot save an empty screenshot image." para Save/SaveAs/CopyImage | ExportManager.cpp | export | [x] |
| EXP-42 | “Open Default Screenshots Folder” abre `imageSaveLocation` via KIO | ExportMenu.cpp | KIO shim | [x] |
| EXP-43 | Abrir imagem em apps `image/png` instalados (salva antes se necessário) e "Other Application…" | ExportMenu.cpp | KIO/KService shim + export | [x] |
| EXP-44 | Título da janela atualizado para `Saved` com nome do arquivo; `Unsaved*` em nova captura | SpectacleCore.cpp; SpectacleWindow.cpp | AppActor + WindowHost | [x] |
| EXP-45 | `tempSave()` e export usam timestamp atualizado a cada nova captura/imagem | SpectacleCore.cpp; ExportManager.cpp | AppActor | [x] |
| EXP-46 | Estrutura de saída de erros de salvamento (criar pasta, abrir, escrever, temp, upload) idêntica | ExportManager.cpp | export + messages | [x] |
## REC — Gravação de tela, bandeja, notificações e player

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| REC-01 | Estados `NotRecording`, `Recording`, `Rendering`, `Finished` e `isRecording()` só em Recording | VideoPlatform.h/.cpp | spectacle-record | [x] |
| REC-02 | Modos: Region, Screen, Window com rótulos "Rectangular Region", "Full Screen", "Window" | RecordingModeModel.cpp | AppActor + QML | [x] |
| REC-03 | Formatos: WebM/VP9, MP4/H.264, WebP animado, GIF; extensões e rótulos | VideoFormatModel.cpp; VideoPlatform.cpp | domain + UI | [x] |
| REC-04 | Formatos suportados derivados dos encoders sugeridos pelo backend; áudio só em WebM/MP4 | VideoPlatformWayland.cpp; VideoPlatform.cpp | record-kwin + domain | [x] |
| REC-05 | Início de Region sem rect → `regionRequested` → overlay em modo vídeo | VideoPlatformWayland.cpp | AppActor + WindowHost | [x] |
| REC-06 | Início de Screen/Window sem opções → `org.kde.KWin.queryWindowInfo` | VideoPlatformWayland.cpp | record-kwin (zbus) | [x] |
| REC-07 | Screen: escolhe a tela que contém o cursor; fallback centro da geometria retornada; erro se nenhuma | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-08 | Window: usa `uuid` retornado; erro se vazio; repassa x/y/width/height/caption/desktopFile | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-09 | Cancelamento do usuário no queryWindowInfo → `recordingCanceled` com mensagem por modo | VideoPlatformWayland.cpp | record-kwin + AppActor | [x] |
| REC-10 | Minimiza janelas visíveis que intersectam a área (fecha fullscreen antes), exceto a própria janela do Spectacle | VideoPlatformWayland.cpp | record-kwin + WindowHost | [x] |
| REC-11 | Frame budget: `frameBytes = w*h*4`; máximo = `max(3, 0.75 × memória disponível / frameBytes)` (50 se indisponível; mínimo 3); reavaliado a cada 5 s | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-12 | Streams: `stream_output`, `stream_window`, `stream_region` via `zkde_screencast_unstable_v1` v5 | screencasting.cpp | record-kwin (wayland-client) | [x] |
| REC-13 | Region: x=ceil, y=ceil, w=max(1, floor(right)-x), h=max(1, floor(bottom)-y); scaling 0 se v≥5, senão maior DPR das telas intersectadas | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-14 | Cursor: Embedded quando includePointer; Hidden caso contrário | VideoPlatformWayland.cpp; screencasting.h | record-kwin | [x] |
| REC-15 | Escolha de encoder: formato preferido ou extensão do arquivo de saída (`-o`); VP9→WebM, H264 Main/Base→MP4, WebP, GIF | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-16 | Áudio: `videoRecordSystemAudio` / `videoRecordMicrophone` só enviados se o formato suporta áudio; `isRecordingAudio()` para tooltip/notificação | VideoPlatformWayland.cpp; VideoPlatform.cpp | record-kwin + domain | [x] |
| REC-17 | Saída: sem URL → nome por template no diretório de vídeos + `tempVideoUrl` em `Spectacle.XXXXXX`; com URL → precisa ser arquivo local e formato reconhecido | VideoPlatformWayland.cpp; ExportManager.cpp | record + export | [x] |
| REC-18 | Cria diretórios do arquivo de saída; erro "Unable to create folder" se falhar | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-19 | Stream created → define node, inicia recorder, estado Recording; estado do recorder Idle/Recording/Rendering reflete na plataforma | VideoPlatformWayland.cpp | record-kwin + spectacle-record | [x] |
| REC-20 | Stream failed → estado NotRecording + `recordingFailed`; stream closed → finaliza + mensagem específica (tela/janela/região) | VideoPlatformWayland.cpp | record-kwin | [x] |
| REC-21 | Gravação concorrente: ignora novo start se Recording/Rendering; enfileira start se futuro anterior não terminou | VideoPlatformWayland.cpp | spectacle-record | [x] |
| REC-22 | Tempo gravado atualizado a cada 1 s; `recordedTime()` e `timeFromMilliseconds` (formato KFormat, fold horas < 1h) | VideoPlatform.cpp; SpectacleCore.cpp | spectacle-record + domain | [x] |
| REC-23 | `finishRecording()` → stop; estado Rendering → Finished; `recordingSaved` → exportVideo(autoExportActions + Save) para Vídeos/Screencasts | VideoPlatformWayland.cpp; SpectacleCore.cpp | AppActor + export | [x] |
| REC-24 | Ativação (atalho/CLI/D-Bus) durante gravação finaliza e retorna (não inicia nova captura) | SpectacleCore::activate | AppActor | [x] |
| REC-25 | Bandeja SNI só durante gravação: categoria SystemServices, sem ações padrão, tooltip "Spectacle is Recording [with Sound]" | SpectacleCore.cpp | TrayService (ksni) | [x] |
| REC-26 | Bandeja: clique finaliza; ícones WebP start → pulse com pausa estática; fallback `media-record` + aviso se sem WebP animado | SpectacleCore.cpp; icons/ | TrayService + assets | [x] |
| REC-27 | Tooltip/subtítulo: "Time recorded: %1\nClick to finish recording"; em Rendering "Click to stop rendering early (this will lose data)" | SpectacleCore.cpp | TrayService | [x] |
| REC-28 | Notificação `recordingStarted` transitória (fecha em 4 s ou ao sair de Recording) com instrução do ícone/atalho (Meta+R ou atalho do modo) | SpectacleCore.cpp; spectacle.notifyrc | Notifier | [x] |
| REC-29 | Notificação `recordingSaveInProgress` ao entrar em Rendering; fecha ao sair | SpectacleCore.cpp | Notifier | [x] |
| REC-30 | Notificação `recordingSaved` com título pelo modo, texto com nome/link/pasta (Vídeos/Screencasts), ação Open | SpectacleCore.cpp | Notifier | [x] |
| REC-31 | Aba Recording e menu New Recording desabilitados sem suporte, tooltip "This feature is not supported on the current platform" | DialogPage.qml; RecordingModeMenuButton.qml | QML + AppActor state | [x] |
| REC-32 | X11/Null: mensagem "Screen recording is not available on X11." ao tentar gravar | PlatformNull.cpp | RecordBackend Null | [x] |
| REC-33 | Player GIF/WebP: AnimatedImage, clique pausa/retoma, sem seek | RecordingView.qml | QML (Qt Multimedia) | [x] |
| REC-34 | Player WebM/MP4: MediaPlayer + VideoOutput + AudioOutput; barra no hover com play/pause, seek (se seekable), posição/duração; pausa ao carregar/parar; clique alterna play | RecordingView.qml | QML (Qt Multimedia) | [x] |
| REC-35 | Viewer em modo vídeo: Copy Location, Save As com texto, Export/Edit/OCR/Copy ocultos ou desabilitados; Recording em andamento mostra "Recording:\n%1" | ViewerPage.qml; RecordingView.qml | QML + AppActor | [x] |
| REC-36 | Exportar vídeo: SaveAs (diálogo com filtro MIME/extensão), salvar move de temp ou copia; mesmo caminho = sucesso; CopyPath; erro se origem/destino inválidos | ExportManager::exportVideo | export + DialogHost | [x] |
| REC-37 | Rótulo/tempo de gravação e ViewModel de estado expostos ao QML (`recordedTime`, `isRecording`, `recordingState`, `formatForPath`, `formatSupportsAudio`) | VideoPlatform.h/.cpp | proxy QML Rust | [x] |
| REC-38 | Limpeza de recursos: recorder/futuro cancelado, bandeja removida, event loop locker liberado ao finalizar/errar | SpectacleCore.cpp; VideoPlatformWayland.cpp | AppActor + record-kwin | [x] |

## OCR — Reconhecimento de texto (Tesseract)

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| OCR-01 | Worker em thread separada; inicialização assíncrona; engine indisponível não derruba o app | OcrManager.cpp | spectacle-ocr | [x] |
| OCR-02 | Status Ready/Processing/Error e `isAvailable`; sinaliza mudança ao QML | OcrManager.h/.cpp | spectacle-ocr + proxy QML | [x] |
| OCR-03 | Descoberta de `*.traineddata` em tessdata/datapath; exclui `osd`; ordena | OcrManager.cpp | spectacle-ocr | [x] |
| OCR-04 | Mapa de códigos Tesseract para códigos de idioma (ex.: deu_frak/deu_latf→de, ell→el, eng→en, epo→eo) e nomes localizados | OcrManager.cpp | spectacle-ocr + i18n | [x] |
| OCR-05 | Limites: 1–4 idiomas; idiomas avulsos também respeitam lista de disponíveis | OcrManager.cpp | spectacle-ocr | [x] |
| OCR-06 | Fallback: configuração salva sem idioma válido → primeiro disponível (não-osd) e persiste a correção | OcrManager.cpp | OCR + Config | [x] |
| OCR-07 | Reconhecer com idiomas configurados; timeout de 30 s; erro ao estourar | OcrManager.cpp | spectacle-ocr | [x] |
| OCR-08 | Reconhecer com idioma avulso; não persiste; restaura idiomas configurados ao final | OcrManager.cpp | spectacle-ocr | [x] |
| OCR-09 | Copiar texto reconhecido para o clipboard | OcrManager.cpp | ClipboardService | [x] |
| OCR-10 | Sinal `textRecognized(texto, idiomasAtivos, sucesso)` ao finalizar | OcrManager.h | spectacle-ocr + AppActor | [x] |
| OCR-11 | Inline: "Extracting text from image..." (Information, OCR, Busy, Delay 200 ms) | SpectacleCore.cpp | InlineMessages | [x] |
| OCR-12 | Inline: "Text extraction completed" (Positive, OCR, Timeout 10 s) | SpectacleCore.cpp | InlineMessages | [x] |
| OCR-13 | Inline: "No text found in the image" (Information, OCR) | SpectacleCore.cpp | InlineMessages | [x] |
| OCR-14 | Inline: "Text extraction failed" (Error, OCR) | SpectacleCore.cpp | InlineMessages | [x] |
| OCR-15 | Inline: "OCR is not available." e "No screenshot available." | SpectacleCore.cpp | InlineMessages | [x] |
| OCR-16 | Notificação `ocrTextExtracted`: título "Text Extracted"; texto "Text copied to clipboard.\nLanguages used: …" (1, 2 ou lista); ícone `document-scan` | SpectacleCore.cpp; spectacle.notifyrc | Notifier | [x] |
| OCR-17 | Ação "Open in Text Editor": grava `spectacle_ocr_yyyyMMdd_HHmmss.txt` em temp (autoRemove=false), abre com KIO OpenUrlJob (startup id da notificação, apaga temporário depois) | SpectacleCore.cpp | Notifier + KIO shim + export | [x] |
| OCR-18 | Notificação permanece no histórico até 180 s; mantém app vivo com contador de event loop até expirar | SpectacleCore.cpp | Notifier + AppActor keepalive | [x] |
| OCR-19 | Export menu → "Extract Text by Language": itens por idioma disponível (exceto osd); desabilitado em Processing; mensagens de indisponível/inicializando/sem dados/erro | ExportMenu.cpp | MenuModel + OCR + KIO/OCR | [x] |
| OCR-20 | Botão Extract Text no viewer e no overlay: visível se OCR disponível; fora de vídeo; desabilitado em Processing | ViewerPage.qml; CaptureOverlay.qml; OcrAction.qml | QML + AppActor state | [x] |
| OCR-21 | OCR com overlay aberto: aceita seleção automaticamente e executa OCR após o aceite | SpectacleCore.cpp | AppActor | [x] |
| OCR-22 | `closeAfterOcr`: pula auto-save, copy path e copy image; mantém cópia do texto; fecha janelas após a notificação | SpectacleCore.cpp; Settings | AppActor + OCR | [x] |
| OCR-23 | Fluxo OCR normal (sem closeAfterOcr) combina com autoExportActions e mantém viewer | SpectacleCore.cpp | AppActor | [x] |
| OCR-24 | Preferências → General → OCR: checkboxes de idiomas com scroll; desabilita não marcados ao atingir 4; 5º marcado desmarca o último excedente; desmarcar o último restaura o padrão (eng ou primeiro); desabilitados durante Processing; estado modificado | OcrLanguageSelector.cpp; GeneralOptions.ui | Settings UI + OCR | [x] |
| OCR-25 | Preferências: checkbox "Close after extraction (skips auto-save)" + tooltip; oculto quando OCR indisponível | GeneralOptionsPage.cpp; GeneralOptions.ui | Settings UI | [x] |
| OCR-26 | Preferências: quando OCR indisponível, mensagem "OCR functionality is not available" + tooltip de pacotes; esconde seletor/checkbox | GeneralOptionsPage.cpp; GeneralOptions.ui | Settings UI | [x] |
| OCR-27 | Suspender sincronização de OCR durante edição de Preferências e retomar ao salvar/fechar | SettingsDialog.cpp; OcrManager.cpp | Settings UI + OCR | [x] |
| OCR-28 | OCR em imagem editada/anotada: usa imagem renderizada atual (`syncExportImage`) | SpectacleCore.cpp | AnnotationBridge + AppActor | [x] |
## UID — DialogPage (janela inicial / diálogo)

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| UID-01 | Modo Dialog com tamanho fixo ao conteúdo (mínimo = máximo implícito); fundo `QPalette::Window` | ViewerWindow.cpp; DialogPage.qml | WindowHost + QML | [x] |
| UID-02 | Arrastar a janela por qualquer área vazia via `startSystemMove()` (sem quebrar cliques) | DialogPage.qml | QML | [x] |
| UID-03 | Cabeçalho com `Kirigami.NavigationTabBar`: abas "Screenshot" (camera-photo, padrão) e "Recording" (camera-video) | DialogPage.qml | QML | [x] |
| UID-04 | Aba Recording desabilitada quando não há modos de gravação; tooltip "This feature is not supported on the current platform" | DialogPage.qml | QML + AppActor | [x] |
| UID-05 | Lista de mensagens inline no cabeçalho (largura total, animações) | DialogPage.qml; InlineMessageList.qml | InlineMessages + QML | [x] |
| UID-06 | Aba Screenshot: layout 2×2 TopToBottom, título "Take a Screenshot:" | DialogPage.qml | QML | [x] |
| UID-07 | Coluna de modos de captura dinâmica (CaptureModeButtonsColumn) com todos os modos suportados | DialogPage.qml; CaptureModeButtonsColumn.qml | QML + CaptureModeModel | [x] |
| UID-08 | Botão de modo durante atraso: vira "Cancel (N seconds)" com ícone cancelar, barra de progresso e clique cancela | CaptureModeButtonsColumn.qml | QML + AppActor | [x] |
| UID-09 | Título "Options" na coluna de configurações | DialogPage.qml | QML | [x] |
| UID-10 | Checkbox "Include mouse pointer" + tooltip; ligado a `Settings.includePointer` | CaptureSettingsColumn.qml | QML + Settings | [x] |
| UID-11 | Checkbox "Include window titlebar and borders" + tooltip; ligado a `includeDecorations` | CaptureSettingsColumn.qml | QML + Settings | [x] |
| UID-12 | Checkbox "Include window shadow" + tooltip; desabilitado se decorações desligadas; ligado a `includeShadow` | CaptureSettingsColumn.qml | QML + Settings | [x] |
| UID-13 | Checkbox "Quit after manual Save or Copy" + tooltip; ligado a `quitAfterSaveCopyExport` | CaptureSettingsColumn.qml | QML + Settings | [x] |
| UID-14 | Checkbox "Capture on click" + tooltip; visível só se backend suporta Immediate ou OnClick | CaptureSettingsColumn.qml | QML + Settings | [x] |
| UID-15 | "Delay:" + DelaySpinBox 0–99 s, "No Delay" em 0, passos inteiros, até 2 casas, validação e locale; desabilitado com Capture on click | DelaySpinBox.qml | QML + Settings | [x] |
| UID-16 | Botões "Configure Spectacle…" (abre Preferências) e "Help" (abre menu Ajuda) | DialogPage.qml | QML + MenuHost/DialogHost | [x] |
| UID-17 | Aba Recording: layout 2×2, título "Make a Recording:" | DialogPage.qml | QML | [x] |
| UID-18 | Botões de modo de gravação (RecordingModeButtonsColumn) com rótulos corretos | RecordingModeButtonsColumn.qml | QML + RecordingModeModel | [x] |
| UID-19 | Configurações de gravação: "Include mouse pointer", "Record system audio", "Record microphone" com checkboxes | RecordingSettingsColumn.qml | QML + Settings | [x] |
| UID-20 | Checkboxes de áudio desabilitados quando formato não suporta + `Accessible.description` + aviso "The selected video format does not support audio." | RecordingSettingsColumn.qml | QML + Settings | [x] |
| UID-21 | Atalho `StandardKey.Preferences` (Ctrl+Shift+,) abre Preferências | DialogPage.qml | QML/WindowHost | [x] |
| UID-22 | Texto de ajuda do modo ao passar o mouse (atalhos globais dos modos) | CaptureModeButtonsColumn.qml | QML | [x] |
| UID-23 | Título da janela no modo Dialog (nome do app) | SpectacleWindow.cpp | WindowHost | [x] |
| UID-24 | Exibição do DialogPage quando `launchonly`, `launchAction=DoNotTakeScreenshot` ou pós-captura sem retorno | SpectacleCore.cpp | AppActor | [x] |

## UIV — ViewerPage (visualização, edição e player)

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| UIV-01 | Header toolbar com ButtonGrid e animações de layout | ViewerPage.qml | QML | [x] |
| UIV-02 | Undo/Redo visíveis apenas em `annotating`; autoRepeat; habilitados por profundidade | ViewerPage.qml; UndoRedoGroup.qml | QML + KQuick | [x] |
| UIV-03 | Save (ícone) visível só fora de vídeo e se ação habilitada | ViewerPage.qml; SaveAction.qml | QML | [x] |
| UIV-04 | Save As: ícone no modo imagem; texto+ícone no modo vídeo | ViewerPage.qml; SaveAsAction.qml | QML | [x] |
| UIV-05 | Copy visível/habilitado só fora de vídeo | ViewerPage.qml; CopyImageAction.qml | QML | [x] |
| UIV-06 | Extract Text visível só fora de vídeo e se OCR disponível; desabilitado em Processing | ViewerPage.qml; OcrAction.qml | QML + AppActor | [x] |
| UIV-07 | Copy Location visível só em modo vídeo | ViewerPage.qml; CopyLocationAction.qml | QML | [x] |
| UIV-08 | Export visível/habilitado só fora de vídeo (menu) | ViewerPage.qml; ExportMenuButton.qml | QML + MenuHost | [x] |
| UIV-09 | Edit… botão checkable alterna `annotating`; só fora de vídeo | ViewerPage.qml; EditAction.qml | QML + AppActor | [x] |
| UIV-10 | Separador entre ações de imagem e menus de modo | ViewerPage.qml | QML | [x] |
| UIV-11 | New Screenshot (menu de modos) | ViewerPage.qml; ScreenshotModeMenuButton.qml | QML + MenuHost | [x] |
| UIV-12 | New Recording (menu de modos; desabilitado sem suporte; tooltip) | ViewerPage.qml; RecordingModeMenuButton.qml | QML + MenuHost | [x] |
| UIV-13 | Options (menu de configurações rápidas + Preferências + Ajuda) | ViewerPage.qml; OptionsMenuButton.qml | QML + MenuHost | [x] |
| UIV-14 | Botões de menu com `Accessible.role: ButtonMenu` e estado `down` ligado à visibilidade do menu | *MenuButton.qml | QML | [x] |
| UIV-15 | Layout normal (não anotando): imagem ajustada à janela (`fitZoom`), zoom mín/máx | ScreenshotView.qml | QML | [x] |
| UIV-16 | Layout anotando: barra lateral esquerda (AnnotationsToolBarContents, TopToBottom, IconOnly, com None) | ViewerPage.qml | QML + KQuick | [x] |
| UIV-17 | Layout anotando: barra inferior (AnnotationOptionsToolBarContents + separador + Zoom label + spinbox) | ViewerPage.qml | QML + KQuick | [x] |
| UIV-18 | Transições de layout (AnchorAnimation/SequentialAnimation, visibilidade de barras) | ViewerPage.qml | QML | [x] |
| UIV-19 | Zoom: label "Zoom:", SpinBox de minZoom×100 a maxZoom×100, passo 25, sufixo %, centralizado à direita, tooltip "Image Zoom" | ViewerPage.qml | QML | [x] |
| UIV-20 | Zoom por Ctrl+wheel (acumulador 120), pinch e teclas ZoomIn/ZoomOut em modo anotação; centralização no cursor/centro | ScreenshotView.qml; ViewerPage.qml | QML | [x] |
| UIV-21 | CropTool e dica de ajuda do Crop no ScreenshotView | ScreenshotView.qml | QML/KQuick | [x] |
| UIV-22 | Arrastar imagem fora de anotação move a janela (`startDrag`); com pan disponível, cursor mão aberta/fechada | ScreenshotView.qml | WindowHost | [x] |
| UIV-23 | Mensagens inline no topo, ancoradas à direita da barra de anotações | ViewerPage.qml | InlineMessages + QML | [x] |
| UIV-24 | Loader central alterna RecordingView (vídeo) e ScreenshotView (imagem) | ViewerPage.qml | QML | [x] |
| UIV-25 | Barra de anotações/rodapé ocultas nos estados normais (imagem não editando e vídeo) | ViewerPage.qml | QML | [x] |
| UIV-26 | Tamanho mínimo calculado (header, barras, 480 px) e aplicado à janela | ViewerPage.qml; ViewerWindow.cpp | WindowHost | [x] |
| UIV-27 | Tamanho da janela viewer restaurado de `[ViewerWindow]` e salvo ao esconder/fechar | ViewerWindow.cpp | WindowHost + Config | [x] |
| UIV-28 | Fundo acompanha paleta do sistema (Base no viewer, Window no diálogo) e muda com ApplicationPaletteChange | ViewerWindow.cpp; SpectacleWindow.cpp | WindowHost | [x] |
| UIV-29 | Títulos: Timer ("N second(s)"), Unsaved*, Saved (nome), Modified (nome*), Previous, default | SpectacleWindow.cpp | AppActor + WindowHost | [x] |
| UIV-30 | Atalhos da janela: Save, Save As, Copy, Print, Preferences, New (Ctrl+N), Help (F1), Cancel/Close/Quit (Esc); teclas não consumidas pela UI | ViewerWindow.cpp; SpectacleWindow.cpp | WindowHost | [x] |
| UIV-31 | Drag & drop da imagem/vídeo no viewer | ViewerWindow.cpp; RecordingView.qml | WindowHost + DnD shim | [x] |
| UIV-32 | Modo vídeo: Save/SaveAs/CopyLocation/Export/Edit/OCR/Undo/Redo conforme regras | ViewerPage.qml; RecordingView.qml | QML + AppActor | [x] |
| UIV-33 | Redimensionamento da janela ajusta o root QML; sem cortar conteúdo | ViewerWindow.cpp | WindowHost | [x] |
| UIV-34 | RTL (`LayoutMirroring`) no viewer e nas barras | ViewerPage.qml | QML | [x] |
| UIV-35 | Menu de contexto de texto nos campos editáveis (zoom, stroke, número, template etc.) | TextContextMenu.cpp; TextContextMenuConnection.qml | TextContextMenu shim/QML | [x] |
| UIV-36 | Estado vazio/erro: viewer criado para exibir erro de captura com mensagem inline | SpectacleCore.cpp | AppActor + InlineMessages | [x] |
## SET — Preferências (SettingsDialog)

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| SET-01 | Diálogo KConfigDialog em modo lista com 4 páginas: General (spectacle), Image Saving (image-x-generic), Video Saving (video-x-generic), Shortcuts (preferences-desktop-keyboard) | SettingsDialog.cpp | settings_dialog_host + QML/Rust | [x] |
| SET-02 | Botões padrão OK/Cancel/Apply/Reset/Help; Apply habilitado conforme alterações (inclui OCR e atalhos); Reset para defaults | SettingsDialog.cpp | settings_dialog_host | [x] |
| SET-03 | Diálogo topmost quando janela pai é topmost; tamanho limitado à altura útil da tela | SettingsDialog.cpp | settings_dialog_host | [x] |
| SET-04 | Suspender sincronização de OCR durante edição; retomar ao salvar/fechar | SettingsDialog.cpp | Config + OCR | [x] |
| SET-05 | General: "When launching Spectacle:" combo com 4 opções (Take rectangular screenshot [padrão], Take full screen screenshot, Use last-used capture mode, Do not take a screenshot automatically) | GeneralOptions.ui | QML + Config | [x] |
| SET-06 | General: "After taking a screenshot:" checkbox "Save file to default folder" (`autoSaveImage`) | GeneralOptions.ui | QML + Config | [x] |
| SET-07 | General: combo `clipboardGroup` com "Do not copy anything" (padrão), "Copy image to clipboard", "Copy file location to clipboard" | GeneralOptions.ui | QML + Config | [x] |
| SET-08 | General: título "While Spectacle is running" + "Press screenshot key to:" combo: Take a new Screenshot (padrão), Open a new Spectacle window, Return focus to Spectacle (removido em Wayland) | GeneralOptions.ui; GeneralOptionsPage.cpp | QML + Config | [x] |
| SET-09 | General: seção "Rectangular Region Selection"; checobox "Use light background" (`useLightMaskColor`) | GeneralOptions.ui | QML + Config | [x] |
| SET-10 | General: checkbox "Accept on click-and-release" (`useReleaseToCapture`) | GeneralOptions.ui | QML + Config | [x] |
| SET-11 | General: "Show magnifier:" combo Never / Always / While holding Shift (padrão) | GeneralOptions.ui | QML + Config | [x] |
| SET-12 | General: "Remember selected area:" combo Never / Always / Until Spectacle is closed (padrão) | GeneralOptions.ui | QML + Config | [x] |
| SET-13 | General: seção "Text Recognition (OCR)" com "Languages for OCR:" + seletor em scroll; 1–4 idiomas; desabilita não marcados no limite; 5º desmarca o último; desmarcar o último restaura o padrão; desabilitados em Processing | GeneralOptions.ui; OcrLanguageSelector.cpp | QML + OCR | [x] |
| SET-14 | General: "Text extraction:" + checkbox "Close after extraction (skips auto-save)" + ícone de ajuda com tooltip | GeneralOptions.ui | QML + Config | [x] |
| SET-15 | General: estado OCR indisponível: esconde seletor/checkbox e mostra "OCR functionality is not available" + tooltip de pacotes | GeneralOptionsPage.cpp; GeneralOptions.ui | QML + OCR state | [x] |
| SET-16 | Image Saving: "Save Location:" KUrlRequester (`imageSaveLocation`) | ImageSaveOptions.ui | QML + DialogHost + Config | [x] |
| SET-17 | Image Saving: "Compression Quality:" slider 0–100 + spinbox `%` + texto "For lossy image formats like JPEG" | ImageSaveOptions.ui; ImageSaveOptionsPage.cpp | QML + Config | [x] |
| SET-18 | Image Saving: qualidade desabilitada para formatos sem perda/sem suporte (PNG, EXR e detectados) | ImageSaveOptionsPage.cpp | QML + export capability | [x] |
| SET-19 | Image Saving: "Filename:" QLineEdit (`imageFilenameTemplate`) | ImageSaveOptions.ui | QML + Config | [x] |
| SET-20 | Image Saving: combo de formato preferido com PNG, JPEG, WebP, AVIF, JXL, descrições e habilitação por handler; fallback para PNG se preferido inválido | ImageSaveOptionsPage.cpp | QML + export capabilities | [x] |
| SET-21 | Image Saving: preview do nome gerado (com timestamp/título reais ou do app) e atualização a cada mudança | ImageSaveOptionsPage.cpp; SaveOptionsUtils.h | QML + domain/filename | [x] |
| SET-22 | Image Saving: tabela de placeholders clicável (insere token no template), "Show More"/"Show Fewer", linha `/` para subpasta | SaveOptionsUtils.h; ImageSaveOptionsPage.cpp | QML + Config | [x] |
| SET-23 | Image Saving: digitar extensão reconhecida no fim do template remove a extensão e troca o formato para o correspondente | ImageSaveOptionsPage.cpp | QML/AppActor | [x] |
| SET-24 | Video Saving: "Save Location:" KUrlRequester (`videoSaveLocation`) | VideoSaveOptions.ui | QML + DialogHost + Config | [x] |
| SET-25 | Video Saving: combo de formato de vídeo (VideoFormatModel) com formatos suportados | VideoSaveOptionsPage.cpp; VideoFormatComboBox.cpp | QML + AppActor | [x] |
| SET-26 | Video Saving: "Filename:" QLineEdit (`videoFilenameTemplate`) com auto-seleção de formato ao digitar extensão | VideoSaveOptionsPage.cpp | QML + Config | [x] |
| SET-27 | Video Saving: preview do nome + tabela de placeholders clicável (Mostrar Mais/Menos) | VideoSaveOptionsPage.cpp | QML + domain/filename | [x] |
| SET-28 | Video Saving: atualização do preview ao mudar formato ou template | VideoSaveOptionsPage.cpp | QML | [x] |
| SET-29 | Shortcuts: editor global com as 10 ações (nomes/rótulos do ShortcutActions), alteração, reset, Default | ShortcutsOptionsPage.cpp | settings_dialog_host + GlobalShortcuts | [x] |
| SET-30 | Shortcuts: estado modificado alimenta Apply e Cancel restaura alterações não salvas | ShortcutsOptionsPage.cpp | settings_dialog_host | [x] |
| SET-31 | General: títulos de seção "While Spectacle is running", "Rectangular Region Selection", "Text Recognition (OCR)" com níveis visuais corretos | GeneralOptionsPage.cpp | QML | [x] |
| SET-32 | Todos os widgets refletem alterações externas (atalhos/menu) e gravam imediatamente no Config ao aplicar | KConfigDialog | QML + Config | [x] |
| SET-33 | Diálogo acessível por Options menu, DialogPage ("Configure Spectacle…"), Ctrl+Shift+, e tecla Preferences | * | QML + MenuHost | [x] |

## MNU — Menus e diálogos

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| MNU-01 | Base `SpectacleMenu`: popup ancorado a QQuickItem; Wayland usa propriedades de âncora/gravidade/ajuste; X11 calcula ponto e reposiciona se estourar a tela; fecha ao clicar fora | SpectacleMenu.cpp | MenuHost shim | [x] |
| MNU-02 | Options: seção "Screenshot Settings" + Include mouse pointer (checkbox + tooltip) | OptionsMenu.cpp | MenuModel + shim | [x] |
| MNU-03 | Options: Include window titlebar and borders + tooltip | OptionsMenu.cpp | MenuModel + shim | [x] |
| MNU-04 | Options: Include window shadow + tooltip | OptionsMenu.cpp | MenuModel + shim | [x] |
| MNU-05 | Options: Quit after manual Save or Copy + tooltip | OptionsMenu.cpp | MenuModel + shim | [x] |
| MNU-06 | Options: separador + Capture On Click (se suportado) + "Delay:" SmartSpinBox 0–999 s, 1 casa, passo 1, "No Delay"; desabilitado com On Click | OptionsMenu.cpp; SmartSpinBox | MenuModel + shim | [x] |
| MNU-07 | Options: seção "Recording Settings" + Include mouse pointer, Record system audio, Record microphone + tooltips | OptionsMenu.cpp | MenuModel + shim | [x] |
| MNU-08 | Options: separador + Preferences… + submenu Help; checkboxes mantêm menu aberto ao clicar/Enter/Espaço | OptionsMenu.cpp | MenuModel + shim | [x] |
| MNU-09 | Screenshot Modes: itens dinâmicos do CaptureModeModel com atalhos globais atuais; clique captura e salva captureMode | ScreenshotModeMenu.cpp | MenuModel + AppActor | [x] |
| MNU-10 | Recording Modes: itens dinâmicos do RecordingModeModel com atalhos globais; clique inicia gravação | RecordingModeMenu.cpp | MenuModel + AppActor | [x] |
| MNU-11 | Export: "Open Default Screenshots Folder" | ExportMenu.cpp | MenuModel + KIO shim | [x] |
| MNU-12 | Export: "Print" (diálogo; em overlay aceita seleção antes) | ExportMenu.cpp | MenuModel + PrintService | [x] |
| MNU-13 | Export: submenu "Extract Text by Language" (OCR) | ExportMenu.cpp | MenuModel + OCR | [x] |
| MNU-14 | Export: submenu "Share" (Purpose) quando compilado, com atualização/reload e tratamento de erro | ExportMenu.cpp | Purpose shim | [x] |
| MNU-15 | Export: aplicativos instalados para `image/png` (nome/ícone, salva antes se necessário) | ExportMenu.cpp | MenuModel + KService/KIO shim | [x] |
| MNU-16 | Export: "Other Application…" (KStandardShortcut::open) | ExportMenu.cpp | MenuModel + KIO shim | [x] |
| MNU-17 | Help: Handbook (docs), What's This?, Report Bug…, Switch Application Language…, About Spectacle…, About KDE… | HelpMenu.cpp; KHelpMenu | help_bridge shim | [x] |
| MNU-18 | Help: diálogos com parent transiente correto e foco acima da janela fullscreen | HelpMenu.cpp | help_bridge shim | [x] |
| MNU-19 | Diálogo Salvar como (imagem): todos os filtros MIME suportados, diretório/nome/sufixo padrão e seleção do filtro | ExportManager.cpp | DialogHost shim | [x] |
| MNU-20 | Diálogo Salvar como (vídeo): filtro MIME/extensão, diretório, nome e sufixo | ExportManager.cpp | DialogHost shim | [x] |
| MNU-21 | Diálogo de impressão: alta resolução, cópia para impressora | ExportMenu.cpp; ExportManager.cpp | PrintService shim | [x] |
| MNU-22 | Diálogo de cor: QColorDialog com canal alpha; aplica a ferramenta ou item selecionado | SpectacleWindow.cpp | DialogHost shim | [x] |
| MNU-23 | Diálogo de fonte: QFontDialog não modal, topmost se necessário, normaliza estilo e aplica | SpectacleWindow.cpp | DialogHost shim | [x] |
| MNU-24 | Mensagens de erro em GUI/DBus via KMessageBox; em background, aviso no stderr | SpectacleCore.cpp | DialogHost/Notifier | [x] |
| MNU-25 | Ajuda contextual/tooltips de cabeçalhos e botões conforme textos do QML | QML | QML | [x] |
| MNU-26 | Menu de contexto de texto (copiar, colar, selecionar tudo, etc.) nos campos de texto | TextContextMenu.cpp | TextContextMenu | [x] |
## SYS — Integrações de sistema e metadados do app

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| SYS-01 | Metadados do .desktop: Name, GenericName, Comment, Categories Qt;KDE;Utility, Icon=spectacle, Exec, Type=Application, StartupNotify=false, X-DocPath, Keywords | desktop/org.kde.spectacle.desktop.cmake | packaging + AboutData | [x] |
| SYS-02 | 10 atalhos globais com defaults: Launch (Print, Meta+Shift+S), FullScreen (Shift+Print), CurrentMonitor (nenhum), ActiveWindow (Meta+Print), Region (Meta+Shift+Print), WindowUnderCursor (Meta+Ctrl+Print), RecordScreen (Meta+Alt+R), RecordWindow (Meta+Ctrl+R), RecordRegion (Meta+Shift+R, Meta+R), OpenWithoutScreenshot (nenhum) | ShortcutActions.cpp; SpectacleCore.cpp | GlobalShortcuts + AppActor | [x] |
| SYS-03 | Nomes internos dos atalhos iguais aos Desktop Actions (`FullScreenScreenShot`, …, `RecordRegion`, …, `OpenWithoutScreenshot`, `_launch`) | ShortcutActions.cpp | packaging + GlobalShortcuts | [x] |
| SYS-04 | Componente KGlobalAccel = `org.kde.spectacle.desktop`; registro e leitura dos atalhos atuais via D-Bus | ShortcutActions.cpp; CaptureModeModel.cpp | GlobalShortcuts (zbus) | [x] |
| SYS-05 | Rótulos dinâmicos: "Capture Selected Window" em Wayland vs "Capture Window Under Cursor" em X11 | ShortcutActions.cpp; CaptureModeModel.cpp | AppActor + i18n | [x] |
| SYS-06 | Ativar/desativar gravação por atalho global: se gravando, finaliza; senão inicia modo correspondente | SpectacleCore::activateAction | AppActor | [x] |
| SYS-07 | Notificação `newScreenshotSaved` (título pelo modo, texto com nome/link, ação Open, ação Annotate, URLs, 10 s de histórico) | SpectacleCore.cpp; spectacle.notifyrc | Notifier | [x] |
| SYS-08 | Notificação `recordingStarted` | spectacle.notifyrc; SpectacleCore.cpp | Notifier | [x] |
| SYS-09 | Notificação `recordingSaveInProgress` | spectacle.notifyrc; SpectacleCore.cpp | Notifier | [x] |
| SYS-10 | Notificação `recordingSaved` | spectacle.notifyrc; SpectacleCore.cpp | Notifier | [x] |
| SYS-11 | Notificação `ocrTextExtracted` | spectacle.notifyrc; SpectacleCore.cpp | Notifier | [x] |
| SYS-12 | `spectacle.notifyrc` instalado com os 5 eventos, nomes, comentários, ação Popup | desktop/spectacle.notifyrc | packaging | [x] |
| SYS-13 | Ação "Open" da notificação abre o arquivo via KIO com startup id | SpectacleCore.cpp | Notifier + KIO shim | [x] |
| SYS-14 | Ação "Annotate" da notificação abre `--new-instance -E arquivo` | SpectacleCore.cpp | AppActor + Notifier | [x] |
| SYS-15 | Unity Launcher: reset de progresso no início e atualização durante atraso | SpectacleCore.cpp | LauncherProgress | [x] |
| SYS-16 | Sessão: desabilita restauração (RestartNever em commitDataRequest/saveStateRequest) | Main.cpp | AppActor/plataforma | [x] |
| SYS-17 | Token `XDG_ACTIVATION_TOKEN` lido e reaplicado às janelas ao mostrar; limpo após uso | SpectacleCore.cpp; SpectacleWindow.cpp | WindowHost | [x] |
| SYS-18 | AboutData: nome "Spectacle", versão, descrição "KDE Screenshot Utility", licença GPL v2, autores, logo/ícone, domínio org.kde | Main.cpp | AboutData + help_bridge | [x] |
| SYS-19 | Fallback de ícone do tema `breeze` | Main.cpp | WindowHost/plataforma | [x] |
| SYS-20 | Bloqueio em Wayland sem KWin (mensagem exata e comportamento por modo) | Main.cpp | AppActor | [x] |
| SYS-21 | Logging: categoria `spectacle` (SPECTACLE_LOG) e avisos relevantes no stderr | CMakeLists; DebugUtils.h; código | tracing + debug category | [x] |
| SYS-22 | Keepalive do processo enquanto notificações/gravação/OCR estão ativos (equivalente a QEventLoopLocker) | SpectacleCore.cpp | AppActor keepalive counters | [x] |
| SYS-23 | Janela sem ícone próprio via QIcon::setWindowIcon? (programLogo no AboutData; não criar pixmaps de ícone de janela extras) | Main.cpp; README | WindowHost | [x] |
| SYS-24 | Traduções de `.desktop` (Name/Comment/GenericName/Keywords/ações) e AppStream preservadas no pacote | desktop/ | packaging | [x] |
| SYS-25 | Ligação de ações do app com DBus activation do desktop file (sem segunda instância) | .desktop; Main.cpp | IPC + packaging | [x] |

## CFG — Configuração, persistência e migrações

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| CFG-01 | `General/launchAction` (Enum; default TakeRectangularScreenshot) | spectacle.kcfg | Config | [x] |
| CFG-02 | `General/printKeyRunningAction` (Enum; default TakeNewScreenshot) | spectacle.kcfg | Config | [x] |
| CFG-03 | `General/autoSaveImage` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-04 | `General/closeAfterOcr` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-05 | `General/clipboardGroup` (Enum; default PostScreenshotDoNothing) | spectacle.kcfg | Config | [x] |
| CFG-06 | `General/useLightMaskColor` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-07 | `General/showMagnifier` (Enum; default ShowMagnifierShiftHeld) | spectacle.kcfg | Config | [x] |
| CFG-08 | `General/useReleaseToCapture` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-09 | `General/rememberSelectionRect` (Enum; default UntilClosed) | spectacle.kcfg | Config | [x] |
| CFG-10 | `General/ocrLanguages` (StringList; default ["eng"]) | spectacle.kcfg | Config | [x] |
| CFG-11 | `GuiConfig/selectionRect` (RectF; default 0,0,0,0) | spectacle.kcfg | Config | [x] |
| CFG-12 | `GuiConfig/captureOnClick` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-13 | `GuiConfig/includePointer` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-14 | `GuiConfig/videoIncludePointer` (Bool; default true) | spectacle.kcfg | Config | [x] |
| CFG-15 | `GuiConfig/videoRecordSystemAudio` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-16 | `GuiConfig/videoRecordMicrophone` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-17 | `GuiConfig/includeDecorations` (Bool; default true) | spectacle.kcfg | Config | [x] |
| CFG-18 | `GuiConfig/includeShadow` (Bool; default true) | spectacle.kcfg | Config | [x] |
| CFG-19 | `GuiConfig/quitAfterSaveCopyExport` (Bool; default false) | spectacle.kcfg | Config | [x] |
| CFG-20 | `GuiConfig/captureDelay` (Double, segundos; default 0) | spectacle.kcfg | Config | [x] |
| CFG-21 | `GuiConfig/captureMode` (Enum CaptureModeModel::CaptureMode; default AllScreens) | spectacle.kcfg | Config | [x] |
| CFG-22 | `ImageSave/imageSaveLocation` (Url; default Pictures/Screenshots/) | spectacle.kcfg | Config | [x] |
| CFG-23 | `ImageSave/imageCompressionQuality` (UInt 0–100; default 90) | spectacle.kcfg | Config | [x] |
| CFG-24 | `ImageSave/preferredImageFormat` (String; default png) | spectacle.kcfg | Config | [x] |
| CFG-25 | `ImageSave/imageFilenameTemplate` (String; default traduzido Screenshot_<yyyy><MM><dd>_<HH><mm><ss>) | spectacle.kcfg | Config | [x] |
| CFG-26 | `ImageSave/lastImageSaveLocation` (Url; default imageSaveLocation()) | spectacle.kcfg | Config | [x] |
| CFG-27 | `ImageSave/lastImageSaveAsLocation` (Url; default imageSaveLocation()) | spectacle.kcfg | Config | [x] |
| CFG-28 | `VideoSave/videoSaveLocation` (Url; default Movies/Screencasts/) | spectacle.kcfg | Config | [x] |
| CFG-29 | `VideoSave/preferredVideoFormat` (Enum; default WebM_VP9) | spectacle.kcfg | Config | [x] |
| CFG-30 | `VideoSave/videoFilenameTemplate` (String; default traduzido Screencast_<yyyy><MM><dd>_<HH><mm><ss>) | spectacle.kcfg | Config | [x] |
| CFG-31 | `VideoSave/lastVideoSaveLocation` (Url) | spectacle.kcfg | Config | [x] |
| CFG-32 | `VideoSave/lastVideoSaveAsLocation` (Url) | spectacle.kcfg | Config | [x] |
| CFG-33 | `translatedScreenshotsFolder` e `translatedScreencastsFolder`: nome traduzido persistido uma vez | spectacle.kcfg (code) | Config | [x] |
| CFG-34 | Tamanho da janela viewer em `[ViewerWindow]` (KWindowConfig) restaurado/salvo | ViewerWindow.cpp | WindowHost + Config | [x] |
| CFG-35 | Preferências da KQuickImageEditor no grupo `[Annotations]` do `spectaclerc` (larguras 4/20/4/4/2/2, cores, fills, forças 0,25, fontes, sombras, ferramenta ativa) preservadas | annotationconfig.kcfg; spectaclerc real 6.8.4 | KQuick config no mesmo KSharedConfig (Trilha A) | [x] |
| CFG-36 | Migração `24.02.0-video_format` (remove opções antigas de vídeo; separa imagem/vídeo) | kconf_update/spectacle-24.02.0-video_format.cpp | Config migrations | [x] |
| CFG-37 | Migração `24.02.0-keep_old_save_location` | kconf_update/spectacle-24.02.0-keep_old_save_location.cpp | Config migrations | [x] |
| CFG-38 | Migração `24.02.0-rename_settings` | kconf_update/spectacle-24.02.0-rename_settings.cpp | Config migrations | [x] |
| CFG-39 | Migração `24.02.0-keep_old_filename_templates` | kconf_update/spectacle-24.02.0-keep_old_filename_templates.cpp | Config migrations | [x] |
| CFG-40 | Migração `24.05.2-change_placeholder_format` (%) → <token> | kconf_update/spectacle-24.02.0-change_placeholder_format.cpp; spectacle.upd | Config migrations | [x] |
| CFG-41 | Chaves desconhecidas preservadas; escrita atômica; permissões e compatibilidade bidirecional C++ ↔ Rust | KConfig/KSharedConfig | Config | [x] |
| CFG-42 | Leitura de arquivo ausente → defaults; arquivo corrompido/parcial → comportamento seguro sem perda | KConfig | Config | [x] |
| CFG-43 | `spectaclerc` em XDG_CONFIG_HOME (padrão ~/.config/spectaclerc) | KSharedConfig | Config | [x] |
| CFG-44 | Defaults de diretório respeitam XDG (Pictures/Movies) | QStandardPaths; spectacle.kcfg | domain + Config | [x] |
| CFG-45 | `update_info` do kconf_update tratado sem corromper metadados | kconf_update/spectacle.upd | Config migrations | [x] |
## I18N — Idiomas, acessibilidade e apresentação

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| I18N-01 | 58 catálogos `.po` instalados e carregáveis (domínio `spectacle`) | po/ | packaging + KI18n | [x] |
| I18N-02 | Textos da UI QML traduzidos via KI18n (`i18n/i18nc/i18np/i18ncp/xi18nc`) com os mesmos contextos | src/Gui/*.qml | QML + KI18n | [x] |
| I18N-03 | Textos de menus/diálogos/notificações/atalhos/erros traduzidos; nenhuma string nova hardcoded fora de catálogo | C++ + QML | i18n IDs + catálogos | [x] |
| I18N-04 | `pt_BR` e `en` completos para strings existentes e novas; revisão humana de tom/formatação | po/pt_BR; po/en_GB etc. | catálogos + revisão | [x] |
| I18N-05 | Layout RTL (árabe/hebraico) funcional em DialogPage, ViewerPage, overlay e barras | QML `LayoutMirroring` | QML + testes | [x] |
| I18N-06 | Textos do `.desktop` (Name, GenericName, Comment, Keywords, 9 ações) e AppStream traduzidos no pacote | desktop/ | packaging | [x] |
| I18N-07 | Plurais e contextos (segundos, px, pontos, ações, formatos) idênticos | QML/C++ i18n* | KI18n | [x] |
| I18N-08 | Localização de números/datas (DelaySpinBox, zoom, templates de filename) respeita locale do sistema | DelaySpinBox.qml; ExportManager.cpp | domain + QML | [x] |
| I18N-09 | Acessibilidade: `Accessible.role`/`description`, foco forte, tab order, anúncio de mensagens/erros | QML | QML + AT-SPI tests | [x] |
| I18N-10 | Tema claro/escuro (paleta KDE) e ícones do tema (Fallback breeze) preservados em todas as telas | QML; Main.cpp | QML/plataforma | [x] |
| I18N-11 | Renderização de texto nativa (`NativeTextRendering`), elide/wrap e escalabilidade de fonte | SpectacleWindow.cpp; QML | WindowHost/QML | [x] |
| I18N-12 | Troca de idioma pelo menu Help (KSwitchLanguageDialog) funciona e recarrega textos | HelpMenu.cpp | help_bridge shim | [x] |
| I18N-13 | Títulos de janela e textos de notificação traduzidos nos mesmos contextos | SpectacleWindow.cpp; SpectacleCore.cpp | AppActor + i18n | [x] |

## PKG — Build, empacotamento, release e rollback

| ID | Item / comportamento | Fonte v1 | Alvo Rust (Trilha A) | Status |
|---|---|---|---|---|
| PKG-01 | Build reproduzível com toolchain fixa (Rust 1.100+; Qt 6.11+/KF6 6.30+) e `Cargo.lock` versionado | CMakeLists (referência) | workspace + CI | [x] |
| PKG-02 | Instalação do binário `spectacle` e recursos QML/`.ui`/ícones | CMake/install | packaging | [x] |
| PKG-03 | Instalação de `.desktop` (9 ações), service D-Bus, `notifyrc`, AppStream, documentação | desktop/; dbus/; doc/ | packaging | [x] |
| PKG-04 | Instalação das 58 traduções e `kconf_update`/migrações | po/; kconf_update/ | packaging | [x] |
| PKG-05 | Ícones: SVG do app + 3 WebP de gravação (started, pulse, static) e fallback | icons/ | packaging/assets | [x] |
| PKG-06 | Pacote Arch/CachyOS (`PKGBUILD`) instalável e funcional | — | packaging/arch | [x] |
| PKG-07 | Tarball genérico com script de instalação/desinstalação | — | packaging/tarball | [x] |
| PKG-08 | Pacotes `.deb`/`.rpm` (CPack) e/ou Flatpak manifest | — | packaging | [x] |
| PKG-09 | Conflito/substituição do pacote `spectacle` apenas no release final; pacote `spectacle-rs` separado em alpha/beta | — | packaging | [x] |
| PKG-10 | Workflow de release: build limpo, checksums SHA-256, SBOM, smoke tests em ambiente limpo (Wayland/KWin e X11) | — | .github/workflows/release.yml | [x] |
| PKG-11 | Rollback documentado e testado (reinstalar C++ 6.8.x, ler config Rust de volta) | — | docs + QA | [x] |
| PKG-12 | Documentação: README, guia de migração/rollback, ADRs, matriz de paridade, changelog | README.md; docs/ | docs/ | [x] |
| PKG-13 | Versão e `--version` deixam claro o binário Rust (não finge ser 6.8.80) | — | AppActor/AboutData | [x] |
| PKG-14 | Licenças de terceiros (Qt/KF6/KQuickImageEditor/GStreamer/etc.) e avisos de copyright preservados | LICENSES/ | packaging | [x] |
