# F5 — Status (início): gravação de tela, bandeja, notificações e player

- **Data:** 2026-12-26
- **Escopo iniciado:** criação do crate puro `crates/spectacle-record` (`#![forbid(unsafe_code)]`), sem Qt/IO, com as decisões de `src/Platforms/VideoPlatform.{h,cpp}`, `RecordingModeModel.cpp`, `VideoFormatModel.cpp` e `VideoPlatformWayland.cpp` (frame budget, encoders, áudio).
- **Situação (F5.2):** núcleo puro (`spectacle-record`) + **`VideoFormatModel` QML** + **backend KWin/Wayland** (`spectacle-record-kwin`: `queryWindowInfo` via zbus, cliente Wayland real do protocolo `zkde_screencast_unstable_v1` v3–v5, validação de saída/diretório, controlador com fila de start e mapeamento de estado do recorder). Falta o pipeline real de encode PipeWire/KPipeWire/FFmpeg atrás da trait `Recorder`, a ligação do controlador ao `VideoPlatform`/QML (overlay de vídeo, bandeja, notificações `recordingStarted`/`recordingSaveInProgress`) e a exportação de vídeo (F5.3/F5.4).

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
- `recorder.rs` — trait `Recorder` (`state`, `suggested_encoders`, `configure`, `start`, `stop`, `set_max_pending_frames`, `is_recording_audio`) e `RecorderConfig`; `RecorderState` espelha `PipeWireBaseEncodedStream::State` (Idle/Recording/Rendering/Paused). O pipeline real PipeWire/KPipeWire/FFmpeg será uma implementação da trait na F5.3 (o crate permanece sem `unsafe`).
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

## Próximos passos F5

1. F5.3: implementar o `Recorder` real (KPipeWire/FFmpeg ou `pipewire-rs`) e ligar o `RecordingController` ao `VideoPlatform`/`SpectacleCore` (overlay de vídeo, `recordedTime`/`isRecording`/`recordingState`, `recordingStarted`/`recordingSaveInProgress`, bandeja SNI).
2. F5.3: fluxo de exportação de vídeo (`exportVideo`, Save/SaveAs, temp→destino, CopyPath, `autoExportActions + Save`), `tempVideoUrl` e notificação `recordingSaved` chamando `ExportManager.notifyRecordingSaved`.
3. F5.4: player GIF/WebP/WebM/MP4, modo vídeo no Viewer e limpeza de recursos/event loop locker.
4. Depois: integrar `AnnotationBridge`/`allDone` ao main (F8), Klipper real e pendências F3/F6/F7.
