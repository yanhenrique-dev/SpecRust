# F4 — Status (início): núcleo de exportação em Rust (`spectacle-export`)

- **Data:** 2026-12-26
- **Escopo iniciado:** criação do crate puro `crates/spectacle-export` (`#![forbid(unsafe_code)]`), sem Qt/IO de UI, com as decisões de exportação portadas de `src/ExportManager.cpp` e `SpectacleCore::autoExportActions()` do snapshot C++.
- **Situação (F4.2):** núcleo puro `spectacle-export` + ponte Qt real com Save/SaveAs/CopyImage/CopyPath, KIO remoto (`ListJob`/`MkpathJob`/`FileCopyJob`), `KRecentDocument::add`, `Open Default Screenshots Folder` (invokável + menu Export), clipboard/inline messages de salvar/copiar/erro e `InlineMessageModel.copyToClipboard`/`openContainingFolder` (QClipboard/KIO highlight). Falta Purpose/Share, impressão, DnD, QR, KNotification/background/DBus, `PostScreenshotCopyLocation` end-to-end, abrir em aplicativos e `KSystemClipboard` assíncrono/Klipper.

## Arquivos

### `crates/spectacle-export`

- `src/format.rs` — `ImageFormat` (PNG/JPEG/WebP/AVIF/JXL/GIF/TIFF/BMP/ICO/SVG/EXR), `qt_format`, `preferred_extension`, `mime_type`, `supports_quality`/`is_lossless`; `canonical_suffix` (mapeamento do `QMimeDatabase::preferredSuffix` probado no Qt 6.12.1: `jpeg/jpg/jpe/jfif → jpg`, `tiff/tif → tif`, etc.); `image_file_suffix` (extensão via MIME com fallback para `preferredImageFormat`); `canonical_preferred_format` (`jpeg → jpg`); `can_share_encoded_data` (reuso de bytes salvos para copiar imagem); `writer_quality` (clamp 0–100, só formatos com perda) e `writer_compression` (PNG fixo em 50; `PNG_COMPRESSION = 50`, `DEFAULT_IMAGE_QUALITY = 90`).
- `src/naming.rs` — `truncated_filename` (230), `auto_increment_filename` (`base.ext`, `base-1.ext`, … até overflow `base-OVERFLOW-<n>.ext`) e `autosave_filename` (usa o `format_filename` do domínio com localização de salvamento para `<#>`, junta diretório base, acrescenta `preferredImageFormat` em minúsculas e aplica auto-incremento).
- `src/temp_workspace.rs` — `TempWorkspace::create_in` (`Spectacle.XXXXXX` com permissão 0700 e `lockfile` 0600 contendo o PID), `cleanup_old_unlocked` (remove diretórios `Spectacle.??????` sem lock, com lock stale de PID morto; preserva os ativos) e `temp_save_path` (remove subdiretórios do nome formatado, sufixo via `image_file_suffix`, auto-incremento contra nomes já usados na sessão).
- `src/local_save.rs` — `clean_path`, `ensure_location_exists` (resolve `file://…`, limpa e cria diretório), `create_parent_directory`, `write_local_file_atomic` (equivalente a `QSaveFile`: temporário no mesmo diretório + fsync + rename, preservando o arquivo antigo em falha), `write_temp_file` (gravação atômica + permissão 0400 `ReadUser` no Unix).
- `src/error.rs` — `ExportError` com as mensagens-fonte do `ExportManager.cpp` (imagem vazia, nome inválido, criar diretório, abrir/escrever arquivo, arquivo temporário, diretório/upload remoto, erros de vídeo, impressão e share).
- `src/actions.rs` — `StartMode` (`Gui`/`Background`/`Dbus`), `CliExportOptions`, `AutoExportSettings`, `auto_export_actions` (porte fiel de `SpectacleCore::autoExportActions`), `should_copy_path` (inclui `PostScreenshotCopyLocation` após salvar) e `should_quit_after_export`.
- `src/session.rs` — `ExportSession` (estado `imagePresent`, `imageSavedNotInTemp`, timestamp, `tempFile` reutilizável/removido, nomes temporários usados) e `ImageExportPlan` (`plan_image_export`: valida imagem vazia, resolve autosave quando não há URL, escolhe `save_suffix`, decide reuso de bytes para clipboard, aplica dedupe do clipboard, e escolhe o caminho de `CopyPath` entre salvo, `lastImageSaveLocation` ou `tempSave()`).
- **37 testes** unitários no crate (formatos, sufixos, qualidade, nomes, workspace/lockfile, escrita atômica/permissões, erros, matriz de `autoExportActions`, plano de exportação).

## Evidências

- Log: `fixtures/spikes/spectacle-export-crate.log` — `cargo test -p spectacle-export -p spectacle-domain`: **37 + 40 testes passando** (77 no total).
- `cargo test --workspace`: **147 testes** (110 anteriores + 37 do novo crate); `cargo clippy --workspace --all-targets -- -D warnings` e `cargo fmt --all -- --check` limpos.
- Probe Qt de `QMimeDatabase` (Qt 6.12.1) usado para fixar os sufixos preferidos (`jpeg → jpg`, `tiff → tif`, `heic`, etc.) — mesmos mapeamentos de `canonical_suffix`.

## Itens da matriz cobertos nesta etapa

`EXP-01` (flags/máscaras), `EXP-02` (`autoExportActions`), `EXP-09` (sufixo MIME/extensão/fallback), `EXP-10` (salvamento local atômico + criação de diretório + erros), `EXP-14` (criação do diretório padrão), `EXP-15`–`EXP-18` (placeholders/`<title>`/normalização/numeração sequencial do motor de filename, já portados na F1 e agora integrados ao `autosave_filename`), `EXP-19` (auto-incremento), `EXP-21` (workspace temporário/lockfile/limpeza), `EXP-41` (imagem nula) e `EXP-46` (estrutura de erros). Itens de qualidade/PNG (`EXP-07`/`EXP-08`), `tempSave` completo (`EXP-22`/`EXP-23`/`EXP-45`) ficam `[~]` até a ponte de encode Qt.

## F4.1 — Ponte Qt de encode, clipboard, Save As e `ExportManager` real

### `crates/spectacle-qt/export_shim.h/.cpp`

- `QVariant` carrega a `QImage` (metadados como `ImageMetaData.h`: `windowTitle`, `logicalX/Y`, `subGeometryList` serializado em `QDataStream`).
- `spectacle_qt_export_with_metadata(image, dpr, logicalX, logicalY, subGeometries, windowTitle)` (lista achatada `[x,y,w,h,dpr,…]`) aplica os metadados na `QImage`.
- `spectacle_qt_export_encode_image(image, suffix, quality, compression)`:
  - aplica `scaledImageFromSubGeometry` fiel ao `ExportManager.cpp` (intersecção com canvas lógico, DPR máximo intersectante, `FastTransformation` quando `imageDpr % maxDpr == 0`, `SmoothTransformation` nos demais casos, `None` para o caso inválido/multi-DPR sem escala rápida);
  - `QImageWriter` por sufixo, `setQuality` apenas se `supportsOption(Quality)` e `quality >= 0`, `setCompression` quando `compression >= 0` (PNG com 50 no save); erros registrados em `spectacle_qt_export_last_error()` (`"QImageWriter cannot write image: …"`).
- Clipboard via `QClipboard`: `clipboard_set_image` monta `QMimeData` com `image/<preferido>` primeiro, `setImageData` da imagem escalada sem compressão, `x-kde-force-image-copy` e `application/x-kde-suggestedfilename`; `clipboard_has_same_image` compara com o clipboard atual (regra de `ownsClipboard` exceto no offscreen, onde o plugin sempre retorna `false`); `clipboard_set_text` para CopyPath; getters de leitura usados pelos probes.
- `spectacle_qt_export_open_save_dialog`: `QFileDialog` assíncrono (`open()`), filtros de `QImageWriter::supportedMimeTypes()`, MIME selecionado via `QMimeDatabase`, `setDefaultSuffix`, `selectFile`, invoca `saveAsFinished(bool accepted, QString selectedUrl)` no `ExportManager`.

### `crates/spectacle-qt/src/export_manager.rs`

- Singleton QML `ExportManager` (`ExportManagerRust`), configurável por QML/C++: propriedades `hasImage`, `imageWidth/Height/DevicePixelRatio`, `imageSavedNotInTemp`, `lastError`, `lastExportedUrl`, `lastExportedActions`, `exportCount`, `tempFile`; sinal `imageExported(actions, url)`.
- Invokables: `setImageFromFile`, `clearImage`, `updateTimestamp`, `setTimestamp`, `getAutosaveFilename`, `tempSave`, `exportImage(actions, url)`, `saveAsFinished(accepted, url)`.
- `exportImage`: valida imagem vazia; Save resolve autosave (`ensure_location_exists` + `autosave_filename` com `QtLocaleDateFormatter`/`QLocale` real) ou URL explícita; encode via shim; gravação atômica `write_local_file_atomic`; marca `imageSavedNotInTemp`; CopyImage reutiliza bytes salvos quando o formato preferido casa (`can_share_encoded_data`), aplica dedupe do clipboard, calcula `application/x-kde-suggestedfilename` (basename sem extensão + formato preferido); CopyPath usa URL salvo, `lastImageSaveLocation` ou `tempSave` (workspace `Spectacle.XXXXXX`, permissão 0400, reutilização de temp existente); atualiza `lastImageSaveLocation` e `lastImageSaveAsLocation` no `spectaclerc` (save imediato); emissão de `imageExported`.
- SaveAs: monta diretório inicial (URL explícita → `lastImageSaveAsLocation` → pasta padrão), nome sugerido pelo template/timestamp ou nome explícito, chama o diálogo e, no `saveAsFinished`, troca `SaveAs` por `Save` (se aceito), atualiza `lastImageSaveAsLocation` (aceito ou cancelado, como no C++), limpa `Save` se cancelado e mantém `imageSavedNotInTemp`/estado.
- `CaptureWindow` (`capture_window.cpp`): em modo Viewer/Diálogo os slots `save()` (17 = Save|UserAction), `saveAs()` (18), `copyImage()` (20) e `copyLocation()` (24 = CopyPath|UserAction) chamam o `ExportManager` real; o overlay continua usando `SelectionEditor.acceptSelection(...)`. `loadPage` (Viewer/Diálogo) alimenta o `ExportManager` com a imagem fake do prelude enquanto o `AnnotationBridge`/captura real entra na F6.
- **Exemplo/probe:** `examples/export_probe.rs` + `export_selftest.cpp` (`fixtures/spikes/spectacle-qt-export.log`): **37 PASS, 0 FAIL** cobrindo shim (PNG/JPEG/WebP/AVIF/JXL suportados, qualidade 10 vs 95, PNG, `scaledImageFromSubGeometry` 64×48@2x + subgeom dpr 1 → 32×24), imagem vazia, autosave com timestamp fixo, colisão `-1`, JPEG explícito, config `lastImageSaveLocation`, CopyImage (MIME/suggested/pixels), reuso de bytes, dedupe, CopyPath temp (0400/reuso), nova imagem removendo temp, CopyPath salvo, SaveAs (propriedades do diálogo, nome sugerido, aceite/cancelamento, config) e slots do `contextWindow`.

### Itens da matriz cobertos na F4.1

`EXP-03` (Save/autosave/imagem vazia), `EXP-04` (Save As + filtros MIME/dir/nome/sufixo), `EXP-05` (cancelar mantém estado), `EXP-06` (PNG/JPEG/WebP/AVIF/JXL conforme handlers), `EXP-07` (qualidade/PNG 50), `EXP-13` (`lastImageSaveLocation`/`AsLocation`), `EXP-22`/`EXP-23` (`tempSave` completo/reuso/limpeza), `EXP-24`/`EXP-26`/`EXP-27` (CopyImage/CopyPath), `EXP-45` (timestamp). `EXP-25`/`EXP-28`/`EXP-44` ficam `[~]` (KSystemClipboard assíncrono/Klipper, `PostScreenshotCopyLocation` end-to-end, título `Saved`).

## F4.2 — KIO remoto, recentes, abrir pasta e mensagens inline

### Shim KIO (`export_shim.cpp` + `build.rs`)

- `build.rs` detecta `libKF6KIOCore.so`/`kio/filecopyjob.h` e define `SPECTACLE_QT_KF6_KIO`, linkando `KF6KIOCore`/`KF6KIOGui`/`KF6CoreAddons`/`KF6Service` (com includes `KIOCore/KIOGui/KIO/KCoreAddons/KConfigCore/KService` e `mkspecs/linux-g++` para `qplatformdefs.h`); sem KIO o build cai em fallback no-op + `cargo:warning`.
- `spectacle_qt_export_remote_save(encoded, url, default_dir_url)`: `KIO::listDir` (ListJob) no diretório remoto; se falhar, `KIO::mkpath(dirUrl, default_dir)` (MkpathJob) com erro `"Cannot save screenshot because creating the remote directory failed:\n…"`; grava os bytes em `QTemporaryFile` (`"Cannot save screenshot. Error while writing temporary local file."`) e envia com `KIO::file_copy` (FileCopyJob), erro `"Unable to save image. Could not upload file to remote location."`.
- `spectacle_qt_export_add_recent_document(url)` chama `KRecentDocument::add(QUrl(url), QGuiApplication::desktopFileName())` (desktop file `org.kde.spectacle` no shim de aplicação); `spectacle_qt_export_recent_urls()` lê `KRecentDocument::recentUrls()` para probe.
- `spectacle_qt_export_open_screenshots_folder(url)` usa `KIO::OpenUrlJob` + `KIO::createDefaultJobUiDelegate` (AutoHandlingEnabled), com fallback `false` sem KIO. `ExportManager.openDefaultScreenshotsFolder()` e a ação `Open Default Screenshots Folder` do `ExportMenu` (`menus.rs`) chamam a shim.
- `spectacle_qt_export_highlight_in_file_manager(url)` usa `KIO::highlightInFileManager`; `spectacle_qt_export_clipboard_set_content(QVariant)` implementa `QUrl`/`QString`/`QByteArray` como `InlineMessageModel::copyToClipboard` do C++.

### `ExportManager` e mensagens inline

- `export_image_impl` aceita URL remota (não `file://`) para Save: encode via `QImageWriter` (já escalado) → `remote_save`; atualiza `lastImageSaveLocation` com a URL; `add_recent_document` em todo save bem-sucedido (local/remoto); erro remoto/KIO vira `lastError` + mensagem inline.
- `InlineMessageModel` agora registra a instância no `core_factory` (`spectacle_qt_register_inline_message_model`) e recebe pushes via `spectacle_qt_inline_message_push(text, data, type, subtype, controls, behaviors)`.
- Mensagens de `exportImage` (textos-fonte do `SpectacleCore.cpp`):
  - progresso: `"Saving image…"` (Information/Save/Busy+Delay) ou `"Copying image to the clipboard…"` (Information/Copy/Busy+Delay);
  - sucesso Save: `"The screenshot was saved as <link url=\"…\">arquivo</link>"` (Positive/Save/OpenContainingFolder, data = URL); Save+CopyImage: `"The screenshot was copied to the clipboard and saved as <link…>"`; Save+CopyPath: `"… and its location has been copied to clipboard"`;
  - sucesso CopyImage isolado: `"The screenshot has been copied to the clipboard."` (Positive/Copy/Timeout);
  - erro: `lastError` como Error/Save (ou Error/Copy quando a falha ocorre só na cópia), substituindo o progresso do mesmo subtipo.
- `InlineMessageModel.copyToClipboard`/`openContainingFolder` deixaram de ser no-op (usam as shims de clipboard/KIO highlight); `InlineMessageList.qml` ganhou guarda `&& delegate` no handler assíncrono de incubação (corrige `TypeError: Cannot read property 'actions' of null` quando mensagens são substituídas rapidamente; divergência mínima documentada).

### Evidências F4.2

- `fixtures/spikes/spectacle-qt-export.log`: **50 PASS, 0 FAIL** (novos: `kio_shim_available`, `kio_remote_save_list_mkpath_filecopy`, `kio_remote_save_mkpath_error`, `recent_document_added`, mensagens inline `saved/copied/saved_and_copied/saved_and_copied_location/save_error/empty_image_error`, `inline_copy_to_clipboard`, `open_default_screenshots_folder_invoked`).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.2

`EXP-11` (KIO remoto List/Mkpath/FileCopy + erros), `EXP-12` (`KRecentDocument::add`), `EXP-32` (mensagens inline de salvar/copiar/erro + botões/copyToClipboard), `EXP-42` (`Open Default Screenshots Folder` via KIO). `EXP-25` (KSystemClipboard assíncrono/Klipper) permanece `[~]`.

## Próximos passos da F4

1. `KSystemClipboard` assíncrono/Klipper + `PostScreenshotCopyLocation` end-to-end; KNotification/background/DBus sem GUI (`doNotify` com variantes Pictures/Screenshots/Vídeos e link `#select=`), `quitAfterSaveCopyExport`, `RecentDocuments` também para vídeo.
2. Abrir imagem em apps `image/png` e "Other Application…" (KService/KIO `ApplicationLauncherJob`/`OpenUrlJob`), Purpose/Share, impressão (`QPrintDialog`/`QPrinter` com imagem escalada/centralizada), DnD do viewer (imagem/vídeo, temp + URLs + suggested filename), QR via Prison.
3. Integração real do `AnnotationBridge`/`syncExportImage` (substituindo imagem fake no Viewer) e `autoExportActions` com modos de início; título `Saved` na janela.
4. Matriz de exportação ação × modo × formato × caminho local/remoto e testes de pixels contra o C++.
