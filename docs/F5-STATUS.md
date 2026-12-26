# F5 — Status (início): gravação de tela, bandeja, notificações e player

- **Data:** 2026-12-26
- **Escopo iniciado:** criação do crate puro `crates/spectacle-record` (`#![forbid(unsafe_code)]`), sem Qt/IO, com as decisões de `src/Platforms/VideoPlatform.{h,cpp}`, `RecordingModeModel.cpp`, `VideoFormatModel.cpp` e `VideoPlatformWayland.cpp` (frame budget, encoders, áudio).
- **Situação (F5.1):** núcleo puro de gravação criado e conectado ao `spectacle-qt` (modelo de modos, `VideoPlatform` fake e `ExportManager.notifyRecordingSaved`). Falta o backend real `spectacle-record-kwin`/Wayland (zbus/PipeWire streams), `VideoFormatModel` QML, bandeja SNI, player e fluxo de exportação de vídeo (F5.2+).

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

## Próximos passos F5

1. F5.2: `VideoFormatModel` QML + backend `spectacle-record-kwin` (zbus `queryWindowInfo`, PipeWire streams v5, mapeamento de estado do recorder, fila de start, validação de saída/criação de diretório).
2. F5.3: fluxo de exportação de vídeo (`exportVideo`, Save/SaveAs, temp→destino, CopyPath, `autoExportActions + Save`), notificações `recordingStarted`/`recordingSaveInProgress` e bandeja SNI.
3. F5.4: player GIF/WebP/WebM/MP4, modo vídeo no Viewer e limpeza de recursos/event loop locker.
4. Depois: integrar `AnnotationBridge`/`allDone` ao main (F8), Klipper real e pendências F3/F6/F7.
