# F5 — Status (início): gravação de tela, bandeja, notificações e player

- **Data:** 2026-12-26
- **Escopo iniciado:** criação do crate puro `crates/spectacle-record` (`#![forbid(unsafe_code)]`), sem Qt/IO, com as decisões de `src/Platforms/VideoPlatform.{h,cpp}`, `RecordingModeModel.cpp`, `VideoFormatModel.cpp` e `VideoPlatformWayland.cpp` (frame budget, encoders, áudio).
- **Situação (F5.4):** núcleo puro (`spectacle-record`) + `VideoFormatModel` + `spectacle-record-kwin` + Recorder real KPipeWire + runtime integrado (`VideoPlatform`/`SpectacleCore`/QML, notificações, bandeja, `RecordingSaved`→`exportVideo`) + `tempVideoUrl`/`exportVideo` + **Viewer/RecordingView em modo vídeo**: actions state (Save desabilitado, Save As com texto, Copy Location visível, Copy/Edit/OCR desabilitados, Export oculto), `CaptureWindow.saveAs`/`copyLocation` de vídeo, player WebM/MP4 (`MediaPlayer`+`VideoOutput`+`AudioOutput`, duração/posição/seek, pausa ao carregar, play/pause) e GIF/WebP (`AnimatedImage`, toggle sem seek), heading “Recording:\n%1”, e `recordingSaved` compondo `autoExportActions | Save` (GUI/background, notificação `recordingSaved` com título pelo modo). Falta validação ao vivo KWin→PipeWire em sessão gráfica, ícones animados da bandeja (REC-26), `recordingSaveInProgress`/event loop locker da gravação, overlay de vídeo Region, `VideoPlatform` X11/Null e o restante de F6–F8.

## Arquivos

### `crates/spectacle-record`

- `src/state.rs` — `RecordingSession` (porte de `VideoPlatform::setRecordingState`/`timerEvent`/`setRecordingMode`): estados `NotRecording`/`Recording`/`Rendering`/`Finished`, `is_recording()` só em `Recording`, relógio com início em `Recording`, congelamento do tempo em `Rendering`/`Finished`, reset em `NotRecording`, limpeza do modo ao sair de `Recording`, tick de 1 s (`RECORDED_TIME_TICK_MS = 1000`).
- `src/modes.rs` — `RecordingModes` (Q_FLAG: `SCREEN=1`, `WINDOW=2`, `REGION=4`, `ALL=7`), operações de flags, `recording_mode_for_bit`, `recording_mode_label` ("Rectangular Region"/"Full Screen"/"Window") e `build_recording_items` na ordem Region → Screen → Window do `RecordingModeModel`.
- `src/formats.rs` — `VideoFormats` (flags 1/2/4/8), `Encoder` (`NoEncoder`/`Vp9`/`H264Main`/`H264Baseline`/`Webp`/`Gif`), `format_for_encoder`, `formats_from_encoders` (formatos suportados derivados dos encoders sugeridos), `encoder_for_format` (H.264 prefere Main e cai para Baseline), `format_from_bits`/`format_for_path_bits`/`format_supports_audio_bits`, `format_for_output` (preferido vs extensão de `-o`), `VideoFormatItem`/`video_format_items` (rótulos e extensões do `VideoFormatModel`) e `audio_flags_for_format_bits` (áudio só em WebM/MP4).
- `src/budget.rs` — `frame_bytes(w, h)` = `max(0, w*h*4)`, `available_frames(frame_bytes, memória_disponível)` = `max(3, floor(0.75 × memória / frame_bytes))` ou 50 se memória indisponível/tamanho inválido, `FRAME_BUDGET_RECHECK_MS = 5000`.
- `src/time.rs` — `format_duration(ms)` no formato do `SpectacleCore::timeFromMilliseconds` (KFormat com `FoldHours` abaixo de 1 h; `MM:SS`, senão `HH:MM:SS`).
- **38 testes unitários** no crate (estados/transições/clock, flags/labels, encoders/formatos/áudio, frame budget com fallback/mínimo/truncamento, formatação de tempo).

### Integração `spectacle-qt` (F5.1)

- `Cargo.toml`: dependência de `spectacle-record`.
- `src/core.rs`: `VideoPlatform.formatSupportsAudio`/`formatForPath` delegam a `spectacle_record::format_supports_audio_bits`/`format_for_path_bits`; `SpectacleCore.timeFromMilliseconds` usa `spectacle_record::format_duration` (golden existente preservado).
- `src/recording_mode_model.rs`: `RecordingModeItem`/`build_recording_items` agora vêm de `spectacle_record` (labels/ordem únicos); `ModelsHarness` continua validando o modelo QML.
- `src/export_manager.rs`: novo invocable `notifyRecordingSaved(actions, saveUrl, recordingMode, defaultVideoSaveUrl)` resolve o rótulo via `spectacle_record::recording_mode_for_bit`/`recording_mode_label` e chama `spectacle_qt_export_notify_recording` (evento `recordingSaved`); modo inválido retorna `false` sem notificar. É o ponto de conexão que o fluxo de gravação consumirá na F5.2.

## Evidências F5.1

- `fixtures/spikes/spectacle-record-crate.log`: `cargo test -p spectacle-record` — **38 passed, 0 failed**.
- `fixtures/spikes/spectacle-qt-export.log`: `export_probe` — **108 PASS, 0 FAIL** (novos: `notification_recording_via_export_manager` com título `Rectangular Region`/Screencasts/URL, `notification_recording_invalid_mode_rejected`).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **185 testes**; fmt/clippy limpos.

## Itens da matriz cobertos na F5.1

- `REC-01` (estados e `isRecording()`), `REC-02` (modos/labels/ordem do modelo), `REC-11` (frame budget + intervalo de 5 s), `REC-15` (seleção de formato/encoder e extensão de saída), `REC-22` (relógio/tick de 1 s e formatação do tempo) e `SYS-10` (notificação `recordingSaved` conectada ao `ExportManager`).
- Parciais (`[~]`): `REC-03` (rótulos/extensões puros prontos; falta `VideoFormatModel` QML), `REC-04` (formats/encoders/áudio puros; falta backend sugerir encoders), `REC-16` (gating de áudio puro; falta backend/`isRecordingAudio`), `REC-37` (propriedades QML existem; faltam estado real e testes de estado).

## F5.2 — `VideoFormatModel` QML e backend `spectacle-record-kwin`

### `VideoFormatModel` QML (`spectacle-qt`)

- Novo singleton `VideoFormatModel` (`src/video_format_model.rs`) com `count`, papéis `display`/`format`/`extension`, `setFormats`, `indexOfFormat`, `displayAt`, `formatAt`, `extensionAt`; itens vêm de `spectacle_record::video_format_items` (ordem WebM/VP9, MP4/H.264, WebP animado, GIF; rótulos/extensões do C++).
- `VideoPlatform.setFakeModes` agora atualiza `CURRENT_FORMATS` e faz broadcast via `core_factory` (`spectacle_qt_broadcast_video_formats`), espelhando o connect `supportedFormatsChanged → setFormats` do `VideoFormatModel` C++.
- `ModelsHarness.qml`: novos testes de contagem/linhas/índice/set/restore e fiação plataforma→modelo (models probe 39/0 → **44/0**).

### `crates/spectacle-record-kwin` (42 testes unitários, `#![forbid(unsafe_code)]`)

- `window_info.rs` — cliente zbus bloqueante `KWinWindowInfoClient` chamando `org.kde.KWin.queryWindowInfo` em `/KWin`; parse do mapa `a{sv}` (`uuid`, `x`, `y`, `width`, `height`, `caption`, `desktopFile`); mapeamento de `org.kde.KWin.Error.UserCancel`; `select_screen` (cursor, fallback centro da janela quando cursor é nulo, erro `"Failed to select screen: No screen contained the mouse cursor position"`), `select_window` (uuid vazio → `"Failed to select window: No window found"`) e `query_selection` com mensagens `Screen/Window recording canceled` e `Failed to select screen/window: ...`.
- `wayland.rs` — cliente Wayland real (`wayland-client` + protocolo `zkde_screencast_unstable_v1` v6 gerado por `wayland-scanner`; bind v3..=v5 para receber `created(node)` e suportar `stream_region` com escala 0 em v5); coleta `wl_output`s; implementa `ScreencastBackend` com `stream_output`/`stream_window`/`stream_region`, eventos `Created`/`Serial`/`Failed`/`Closed` e `supports_region_autoscale()` (v≥5).
- `controller.rs` — `RecordingController<S, R, P>`: modos suportados/formatos derivados dos encoders sugeridos; `start` valida modo/backend, resolve formato pela extensão/preferido, cria diretório, consulta `queryWindowInfo` para Screen/Window sem opções (ou usa `RecordOptions`), trata Region sem rect → `RegionRequested`, calcula geometria arredondada/escala (REC-13) e frame budget; fila de start serializada (início durante stream em voo fica pendente; durante Recording/Rendering é ignorado contabilizado em `ignored_starts`); `StreamEvent::Created` escolhe encoder (H.264 Main→Baseline), aplica áudio só em WebM/MP4, configura/starta o `Recorder` e mapeia `RecorderState` (`Idle`→`Finished`+`RecordingSaved`, `Recording`→`Recording`, `Rendering`→`Rendering`, `Paused` ignorado); `Failed`→`NotRecording`+`RecordingFailed`; `Closed`→`Finished`+mensagem específica por modo; `finish_recording` chama `stop`; tick de 1 s e `recheck_frame_budget` (5 s) expostos.
- `recorder.rs` — trait `Recorder` (`state`, `suggested_encoders`, `configure`, `start`, `stop`, `set_max_pending_frames`, `is_recording_audio`) e `RecorderConfig`; `RecorderState` espelha `PipeWireBaseEncodedStream::State` (Idle/Recording/Rendering/Paused). A implementação real fica em `spectacle-qt` (`KpipewireRecorder` sobre o shim C++ KPipeWire, F5.3), mantendo este crate sem `unsafe`.
- `output.rs` — seleção de formato pela extensão/preferido e criação de diretórios com `"Failed to record: Unable to create folder (...)"`.
- `examples/record_kwin_probe.rs` — probe de runtime: caminho real do zbus em sessão privada e handshake Wayland real contra Weston headless (sem o global zkde).

## Evidências F5.2

- `fixtures/spikes/spectacle-record-kwin-crate.log`: `cargo test -p spectacle-record-kwin` — **42 passed, 0 failed**.
- `fixtures/spikes/spectacle-record-kwin-probe.log`:
  - sem Wayland + `dbus-run-session`: `WAYLAND_UNAVAILABLE KWin Screencasting is not available. (Could not find wayland compositor)` e `DBUS_QUERY_ERROR Failed to select screen: The name org.kde.KWin was not provided by any .service files` (chamada zbus real + mapeamento de erro);
  - contra Weston headless: `wayland-client` conecta e falha ao achar o global `zkde_screencast_unstable_v1` → `WAYLAND_UNAVAILABLE KWin Screencasting is not available.`.
  - Limitação de ambiente: não há KWin/Wayland de sessão nem PipeWire/KPipeWire ativo nesta VPS headless, então a gravação ao vivo KWin→PipeWire→encode não pode ser exercitada aqui; o protocolo foi compilado/vinculado e o caminho de conexão real foi executado. O spike F0 (`fixtures/spikes/recording-spike.log`) permanece como evidência do protocolo v5 + PipeWire + VP9/WebM em sessão KDE real.
- `fixtures/spikes/spectacle-qt-models.log`: **44 PASS, 0 FAIL** (inclui `VideoFormatModel`).
- Regressões reexecutadas: Selection 32/0, Geometry 33/0, Overlay 49/0, Pages 63/0, Settings golden, Export 108/0; workspace **228 testes**; fmt/clippy limpos.

## Itens da matriz cobertos na F5.2

- Novos `[x]`: `REC-03` (VideoFormatModel/rótulos/extensões), `REC-04` (formatos derivados de encoders + áudio WebM/MP4), `REC-06` (`queryWindowInfo` via zbus), `REC-07` (seleção de tela por cursor/centro/erro), `REC-09` (cancelamento com mensagem por modo), `REC-13` (arredondamento/escala de região), `REC-14` (cursor Embedded/Hidden), `REC-18` (criação de diretório/erro), `REC-20` (stream failed/closed) e `REC-21` (fila de start/concorrência).
- Parciais (`[~]`): `REC-05` (controller emite `RegionRequested`; falta overlay de vídeo no WindowHost), `REC-08` (uuid/geometria ok; caption/desktopFile ainda não consumidos), `REC-16` (gating de áudio pronto; falta pipeline real/`isRecordingAudio`), `REC-17` (validação de URL local/extensão; falta `tempVideoUrl`/template), `REC-19` (mapeamento de estado testado com recorder fake; falta pipeline PipeWire real) e `REC-37` (propriedades QML existem; falta fiação do estado real).

## F5.3 — Recorder KPipeWire real, integração VideoPlatform/SpectacleCore/QML e `exportVideo`/`tempVideoUrl`

### Recorder real e shim (`recording_shim.h/.cpp` + `src/recording.rs`)

- `build.rs` detecta `libKPipeWireRecord.so`/`libKPipeWire.so` + `pipewirerecord.h` (`SPECTACLE_QT_KPIPEWIRE`, fallback no-op) e `KF6StatusNotifierItem` (`SPECTACLE_QT_KF6_STATUSNOTIFIER`, fallback no-op).
- `recording_shim.cpp`: `PipeWireRecord` real com `configure` (output, encoder VP9/H.264 Main/Baseline/WebP/GIF, `setRecordSystemAudio`/`setRecordMicrophone`, `setMaxPendingFrames`, `setNodeId`, `setObjectSerial`), `start`/`stop`/`state`/`isRecordingAudio` e máscara de `suggestedEncoders`; fallback stub sem KPipeWire.
- `recording_shim.cpp` também implementa: serialização de telas/cursor do `QGuiApplication`/`QCursor`; timer `QTimer` de 1 s invocando `recordingTick` no `VideoPlatform`; notificações `recordingStarted` (título com/sem áudio, fecha em 4 s ou ao sair de Recording) e `recordingSaveInProgress` (fecha ao sair de Rendering); bandeja `KStatusNotifierItem` (SystemServices, sem ações padrão, clique → `finishRecording`) com tooltips/subtítulos de gravação/renderização e limpeza ao terminar.
- `src/recording.rs`: `KpipewireRecorder` implementa `spectacle_record_kwin::Recorder` sobre o shim; `RecordingBackend`/`RecordingRecorder`/`RecordingProvider` escolhem real (Wayland + KWinProvider + KPipeWire) ou fake determinístico para probe; `RecordingRuntime` cria `TempWorkspace`, gera `Screencast_<timestamp>.<ext>`, carrega ambiente (telas/cursor) e dirige o `RecordingController` (start/finish/tick).

### Integração `VideoPlatform`/`SpectacleCore`/QML (`core.rs` + `core_factory.cpp`)

- `VideoPlatform`: invokables `startRecording`, `finishRecording`, `recordingTick`, `setFakeRecording`; processa `RecordEvent` atualizando `recordingState`/`isRecording`/`recordedTime` com sinais, notificações e bandeja; `RecordingFailed/Canceled` publicam inline de erro; `RecordingSaved` chama o exportador (`RecordingSaved` → `exportVideo` Save) e atualiza `SpectacleCore.videoMode/currentVideo` (via `setRecordingVideoUrl`), alternando o Viewer para o `RecordingView`.
- `SpectacleCore`: `startRecording`/`finishRecording`/`recordingTick` delegam ao `VideoPlatform`; `recordedTime` (QString formatado) e `videoMode`/`currentVideo` têm `NOTIFY`/`WRITE` e são atualizados por helpers registrados no `core_factory` (`setRecordedTimeMs`, `setRecordingVideoUrl`).
- `core_factory`: registro do `SpectacleCore`, atualização de tempo/vídeo, push inline de texto e `spectacle_qt_export_manager_export_recording` (chama `ExportManager.exportVideo(1, inputUrl, "")`).

### `tempVideoUrl` / `exportVideo` (`export_manager.rs` + `export_shim.cpp`)

- `tempVideoUrl(filename)`: reutiliza/cria `Spectacle.XXXXXX` (`TempWorkspace`), aplica extensão do formato preferido e auto-incremento contra a pasta de vídeos e o workspace.
- `exportVideo(actions, inputUrl, outputUrl)` retorna `bool` e emite `videoExported`: valida entrada local existente e saída com nome (`ExportError::VideoInputMissing`/`VideoOutputInvalid`); `SaveAs` abre `QFileDialog` com filtro MIME de vídeo/default suffix (`videoSaveAsFinished`, incluindo cancelamento); salva movendo de temp (fallback cópia+remoção) ou copiando; mesmo caminho = sucesso; `CopyPath` (e `PostScreenshotCopyLocation`) copia caminho; atualiza `lastVideoSaveLocation`/`lastVideoSaveAsLocation`, `KRecentDocument`, inline de sucesso/CopyPath ou erro; em background usa `notify_recording` e lifecycle de notificação (`pendingNotifications`/`EventLoopLocker`/250 ms); `UserAction` + `quitAfterSaveCopyExport` fecha janelas.

### Evidências F5.3

- `fixtures/spikes/spectacle-qt-export.log`: **126 PASS, 0 FAIL** (novos: `kpipewire_recorder_shim_available`, `kpipewire_suggested_encoders_mask`, `video_platform_object_from_core`, `recording_fake_starts_via_core`, `recording_started_notification_and_tray`, `recording_time_ticks_update_platform_and_core`, `recording_finish_enters_rendering`, `recording_saved_sets_video_mode_and_tray_cleanup` — verifica `RecordingSaved` → `exportVideo` para `videoSaveLocation`, `videoMode/currentVideo` e inline —, `recording_no_mode_resets_without_notification`, `temp_video_url_in_spectacle_workspace`, `temp_video_url_auto_increments_existing`, `export_video_save_local`, `export_video_moves_from_temp_to_video_save_location`, `export_video_copy_path_without_saving`, `export_video_missing_input_error`, `export_video_invalid_output_error`, `export_video_save_as_dialog_accepted`, `export_video_save_as_cancelled`).
- `fixtures/spikes/spectacle-record-kwin-crate.log`: 42 passed; `spectacle-record-crate.log`: 38 passed; `spectacle-qt-models.log`: 44/0; Selection 32/0, Geometry 33/0, Overlay 49/0, Pages 63/0, Settings golden; workspace **231 testes**; fmt/clippy limpos.
- **Limitação de ambiente:** sem KWin/Wayland/PipeWire daemon ativo na VPS headless, a gravação ao vivo com frames reais não foi executada; o shim KPipeWire compilou/linkou e reportou `available=true` + máscara de encoders nesta máquina (FFmpeg/KPipeWire presentes), e o fluxo completo de estados/tempo/notificações/bandeja/exportação foi exercitado com o transporte fake offscreen. O spike F0 (`fixtures/spikes/recording-spike.log`) permanece como prova do protocolo v5 + PipeWire + VP9 em sessão KDE real.

## Itens da matriz cobertos na F5.3

- Novos `[x]`: `REC-19` (stream created → node/recorder/Recording + mapeamento de estado), `REC-27` (subtítulos da bandeja em Recording/Rendering), `REC-28` (`recordingStarted`), `REC-29` (`recordingSaveInProgress`), `REC-36` (`exportVideo` Save/SaveAs/move/cópia/CopyPath/erros) e `REC-37` (estado/tempo/labels expostos ao QML); `SYS-08` e `SYS-09`.
- Parciais (`[~]`): `REC-23` (fluxo `finish→Rendering→Finished→RecordingSaved→exportVideo` funciona com Save fixo; falta compor `autoExportActions` em background/DBus), `REC-25` (bandeja SNI criada/limpa com categoria/ações/tooltip, sem watcher visual no headless), `REC-35` (Viewer muda para modo vídeo e mostra `RecordingView`; faltam ações Save As/Copy Location específicas e player completo), `REC-05`, `REC-08`, `REC-16`, `REC-17`.

## F5.4 — Viewer/RecordingView em modo vídeo, ações de vídeo e `autoExportActions` no `recordingSaved`

### Player e Viewer (`RecordingView.qml`, `ViewerPage.qml`, `capture_window.cpp`)

- `RecordingView.qml`/`ViewerPage.qml` são os QMLs verbatim do snapshot; o probe agora exercita o fluxo real em offscreen com fixtures ffmpeg geradas no teste (GIF, WebP animado, WebM/VP9 e MP4/H.264):
  - **WebM/MP4:** `MediaPlayer` + `VideoOutput` + `AudioOutput`, `duration`/`position` (>0), label `posição / duração` via `SpectacleCore.timeFromMilliseconds`, barra de seek visível/ligada, pausa automática ao carregar (`onHasVideoChanged`), `setPosition` refletido na barra, play/pause via `togglePlay()` e estado `PlayingState`.
  - **GIF/WebP:** `AnimatedImage` (via `formatForPath`), sem seek (slider oculto), `togglePlay()` pausa/retoma (`playing`).
  - **Gravação em andamento:** `RecordingView` mostra o heading `"Recording:\n%1"` a partir de `videoPlatform.isRecording`/`SpectacleCore.recordedTime`.
- **Ações no Viewer:** probe verifica `Save` desabilitado, `Save As…` habilitado com texto ao lado do ícone em vídeo, `Copy` desabilitado, `Copy Location` visível/habilitado, `Edit…` desabilitado e `Export` oculto.
- **`CaptureWindow` (`capture_window.cpp`):** `saveAs()` e `copyLocation()` agora detectam `SpectacleCore.videoMode` e chamam `ExportManager.exportVideo` (`SaveAs|UserAction = 2|16` / `CopyPath|UserAction = 8|16`) com `currentVideo`; `save()`/`copyImage()` viram no-op em vídeo (botões desabilitados).

### `autoExportActions` no `recordingSaved` (`export_manager.rs` + `core_factory.cpp` + `core.rs`)

- Novo invocable `ExportManager.exportRecordedVideo(inputUrl, modeLabel) -> QString`: compõe `auto_export_actions(startMode, default CLI, video_mode=true, autoSaveImage, clipboardGroup) | Save`, executa `exportVideo` (Saída vazia → pasta de vídeos configurada; `CopyPath` conforme `clipboardGroup`; background usa `notify_recording` com o título pelo modo de gravação) e retorna a URL exportada.
- `core_factory` (`spectacle_qt_export_manager_export_recording`) passa o label do modo (`recording_mode_label`) ao ExportManager; `RecordingSaved` no `SpectacleCore` atualiza `currentVideo`/`videoMode` com a URL exportada.
- `export_video_impl` aceita `recording_label` opcional para a notificação `recordingSaved` (título = modo de gravação).

### Evidências F5.4

- `fixtures/spikes/spectacle-qt-pages.log`: **78 PASS, 0 FAIL** (novos: `viewer_video_media_fixtures_generated`, `viewer_video_load`, `viewer_video_mode_uses_recording_view`, `viewer_video_actions_state`, `recording_view_player_objects_found`, `recording_view_webm_loads_media_player`, `recording_view_webm_time_label`, `recording_view_webm_paused_after_load`, `recording_view_webm_seek_updates_position`, `recording_view_webm_play_pause_toggle`, `recording_view_mp4_loads_media_player`, `recording_view_video_output_present`, `recording_view_gif_uses_animated_image`, `recording_view_webp_uses_animated_image`, `recording_view_shows_recording_heading`).
- `fixtures/spikes/spectacle-qt-export.log`: **130 PASS, 0 FAIL** (novos: `export_recorded_video_auto_export_actions_gui`, `export_recorded_video_auto_export_actions_background_notify`, `viewer_video_copy_location_uses_export_video`, `viewer_video_save_as_uses_export_video`).
- Regressões: Models 44/0, Selection 32/0, Geometry 33/0, Overlay 49/0, Settings golden; `spectacle-record` 38 testes, `spectacle-record-kwin` 42 testes, workspace **231 testes**; fmt/clippy limpos.

## Itens da matriz cobertos na F5.4

- Novos `[x]`: `REC-23` (`finishRecording` → Rendering → Finished → `RecordingSaved` → `exportVideo(autoExportActions | Save)`), `REC-25` (bandeja SNI durante gravação/renderização com categoria/ações/tooltips e limpeza), `REC-33` (player GIF/WebP), `REC-34` (player WebM/MP4 com play/pause/seek/posição/duração) e `REC-35` (Viewer em modo vídeo com ações e heading de gravação).
- Parciais (`[~]`): `REC-38` (bandeja/timer limpos ao finalizar/errar; falta `QEventLoopLocker` dedicado à gravação e cancelamento de futuro), `SYS-22` (locker de notificações implementado; falta contabilizar gravação/OCR) e `REC-05/08/16/17`.

## Próximos passos F5

1. Fechar parciais da F5: ícones animados WebP da bandeja (REC-26), `recordingStarted`/`recordingSaveInProgress`/locker de gravação no `QEventLoopLocker` (REC-38/SYS-22), X11/Null “Screen recording is not available on X11.” (REC-32), overlay de vídeo para Region (REC-05) e `autoExportActions` com flags CLI (`-o/--copy-image/--copy-path`) no `exportRecordedVideo`.
2. Validar em sessão KDE Wayland real a gravação ao vivo KWin→PipeWire→KPipeWire/FFmpeg (VP9/WebM, H.264/MP4, WebP/GIF, áudio sistema/microfone).
3. Iniciar F6 (OCR/anotação) ou F8 (integração `AnnotationBridge`/`allDone` ao main); Klipper real e pendências F3/F7.
