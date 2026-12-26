# F4 — Status (início): núcleo de exportação em Rust (`spectacle-export`)

- **Data:** 2026-12-26
- **Escopo iniciado:** criação do crate puro `crates/spectacle-export` (`#![forbid(unsafe_code)]`), sem Qt/IO de UI, com as decisões de exportação portadas de `src/ExportManager.cpp` e `SpectacleCore::autoExportActions()` do snapshot C++.
- **Situação (F4.8):** núcleo puro `spectacle-export` + ponte Qt real com Save/SaveAs/CopyImage/CopyPath, KIO remoto, `KRecentDocument`, abrir pasta, `KSystemClipboard` assíncrono, `PostScreenshotCopyLocation`, KNotification/ciclo de vida background/DBus, `quitAfterSaveCopyExport`, mensagens inline, impressão (`QPrintDialog`/`QPrinter`), abrir em aplicativos (incluindo **“Other Application…” com `KOpenWithDialog` offscreen**), Share via KDE Purpose, DnD do viewer, QR via Prison, **variantes de notificação para screenshot/Recording** (`newScreenshotSaved`/`recordingSaved`, Pictures/Vídeos/Screencasts/outro caminho/CopyPath) e **bridge `autoExportActions`** no `ExportManager`. Falta o fluxo real de gravação (F5), Klipper real, integração do `AnnotationBridge`/`allDone` ao main (F8) e snapshots/atalhos F3.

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

## F4.3 — `KSystemClipboard` assíncrono, `PostScreenshotCopyLocation` e KNotification/background/DBus

### `KSystemClipboard` assíncrono (`export_shim.cpp` + `build.rs`)

- `build.rs` detecta `libKF6GuiAddons.so`/`ksystemclipboard.h` e define `SPECTACLE_QT_KF6_GUIADDONS` (fallback `QClipboard` + warning).
- `setClipboardMimeDataAsync()` usa `KSystemClipboard::instance()` quando disponível e agenda `setMimeData(data, QClipboard::Clipboard)` via `QMetaObject::invokeMethod(..., Qt::QueuedConnection)` (mesma semântica assíncrona do `ExportManager.cpp`); sem KF6GuiAddons usa `QClipboard` com a mesma fila.
- `clipboard_has_same_image`, `clipboard_text`, `clipboard_has_image`, `clipboard_formats`, `clipboard_data` e `clipboard_suggested_name` leem `KSystemClipboard::mimeData()` (com fallback `QClipboard`); a deduplicação mantém a regra de posse do C++ com exceção para o plugin offscreen (onde `ownsClipboard()` é sempre false).
- Probe: `ksystemclipboard_async_available`, `ksystemclipboard_async_update` (imediatamente após `exportImage(CopyImage)` o clipboard ainda contém o texto anterior; após processar o event loop contém a imagem), além de CopyImage/CopyPath/suggested filename.

### `PostScreenshotCopyLocation` end-to-end

- `Settings` QML ganhou o enum/propriedade `clipboardGroup` (`PostScreenshotDoNothing`/`PostScreenshotCopyImage`/`PostScreenshotCopyLocation`) com `writeClipboardGroup` gravando no `SettingsStore`; helpers `clipboard_group_to_i32`/`from_i32` em `config.rs`.
- `exportImage` já usava `should_copy_path(actions, saved_ok, clipboard_group)`: com `clipboardGroup=PostScreenshotCopyLocation`, um `Save` sem `CopyPath` explícito copia o caminho salvo e escolhe a mensagem inline `"… and its location has been copied to clipboard"`.
- Probe: `settings_clipboard_group_property`, `post_screenshot_copy_location_auto` (clipboard = caminho salvo), `post_screenshot_copy_location_inline_message`.

### KNotification / background / DBus

- `build.rs` detecta `libKF6Notifications.so`/`knotification.h` e define `SPECTACLE_QT_KF6_NOTIFICATIONS` (fallback sem envio, mantendo o registro para probe).
- `spectacle_qt_export_notify_screenshot(actions, saveUrl, modeLabel, defaultImageSaveUrl)` porta `SpectacleCore::doNotify` para screenshots: título = rótulo do modo, texto com as variantes (Pictures, Screenshots quando casa com `imageSaveLocation`, outro caminho, CopyPath com "file path … copied to your clipboard" e CopyImage "A screenshot was saved to your clipboard."), link `#select=<arquivo>`, `setUrls({saveUrl})` e ação padrão "Open" via `KIO::OpenUrlJob`; grava o último evento em thread-local para os testes. Sem `DBUS_SESSION_BUS_ADDRESS` (probes headless) o `sendEvent()` é omitido para não enfileirar eventos sem daemon.
- `ExportManager` ganhou propriedades `startMode` (0=Gui, 1=Background, 2=Dbus), `noNotify` e `captureModeLabel`. Em modo Gui: progresso/sucesso/erro vão para `InlineMessageModel` (como antes). Em Background/Dbus: sem mensagens inline; no sucesso chama a notificação quando `!noNotify`; com `noNotify` não notifica e não cria inline. Erros em background/DBus ficam em `lastError` (sem inline).
- Probe: `notifications_shim_available`, `gui_exports_do_not_notify`, `background_save_notifies` (título "All Screens", texto Screenshots + `#select=background-save.png`, URL), `background_save_copy_path_notifies` (texto CopyPath + clipboard), `background_copy_image_notifies`, `dbus_no_notify_skips_notification_and_inline`.

### Evidências F4.3

- `fixtures/spikes/spectacle-qt-export.log`: **62 PASS, 0 FAIL**, sem `TypeError`/`ReferenceError`.
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.3

`EXP-25` (dedupe + `KSystemClipboard` assíncrono/Klipper-compatible via `x-kde-force-image-copy`) e `EXP-28` (`PostScreenshotCopyLocation` fim-a-fim). `EXP-31` (notificações de vídeo/Recording e integração AppActor) e `EXP-34` (ciclo de vida do processo em background: `EventLoopLocker`/espera de 250 ms no `-n`) ficam `[~]`.

## F4.4 — Ciclo de vida background/DBus (`QEventLoopLocker`, 250 ms, `quitAfterSaveCopyExport`)

### Shim de ciclo de vida (`export_shim.cpp`)

- `spectacle_qt_export_hold_event_loop`/`release_event_loop`/`event_loop_held`: mantém um `QEventLoopLocker` real (thread-local) enquanto há notificações pendentes, liberando quando a última expira; expõe o estado para o probe.
- `spectacle_qt_export_schedule_call(owner, delay_ms, method)`: `QTimer::singleShot` no QObject dono invocando o método (`notificationExpired`, `notificationLifecycleDone`, `allDoneTimeout`).
- `spectacle_qt_export_close_all_windows`: fecha todas as `CaptureWindow` abertas (overlay/viewer/diálogo) via `QGuiApplication::allWindows()`.

### `ExportManager` (`export_manager.rs`)

- Novas propriedades: `allDoneCount`, `pendingNotifications`, `notificationTimeoutMs` (default 10000 ms, mesmo timeout do `doNotify` C++; configurável nos testes), sinal `allDone`.
- **Background/DBus com notificação:** ao exportar com sucesso, notifica e mantém o `QEventLoopLocker` preso (`pendingNotifications++`, timer `notificationTimeoutMs`); `notificationExpired` decrementa pendentes e, quando chega a 0, agenda `notificationLifecycleDone` após **250 ms** de carência (como o `QTimer::singleShot(250)` do `onExpired` C++); então libera o locker, incrementa `allDoneCount`, emite `allDone`.
- **`--nonotify` (`noNotify=true`) em background/DBus:** sem notificação e sem inline; se `actions` inclui `CopyImage`, agenda `allDoneTimeout` para **250 ms** (tempo de entrega do clipboard, Bug 411263); caso contrário incrementa `allDoneCount`/emite `allDone` imediatamente.
- **`quitAfterSaveCopyExport`:** no sucesso, se `actions` inclui `UserAction` e `settings.gui.quit_after_save_copy_export` está ligado, chama `close_all_windows()` (fecha janelas do viewer/overlay como `deleteWindows()` do C++).
- Novo fluxo de regressão do probe cobre notificações de background com expiração limpa antes dos testes seguintes.

### Evidências F4.4

- `fixtures/spikes/spectacle-qt-export.log`: **69 PASS, 0 FAIL** (novos: `background_notifications_lifecycle_cleaned`, `nonotify_copy_image_delays_all_done_250ms`, `notification_holds_event_loop`, `notification_expired_waits_250ms_grace`, `notification_lifecycle_releases_locker_and_all_done`, `quit_after_save_copy_disabled_keeps_window`, `quit_after_save_copy_user_action_closes_windows`; `dbus_no_notify_skips_notification_and_inline` agora verifica `allDoneCount` imediato e locker livre).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.4

`EXP-33` (`quitAfterSaveCopyExport` fecha janelas em ação de usuário) e `EXP-34` (background/DBus: notificação segura o processo via `QEventLoopLocker` até expirar + 250 ms; `--nonotify` encerra após 250 ms quando copia imagem). `EXP-31` permanece `[~]` até as variantes de vídeo/Recording (F5).

## F4.5 — Impressão (`QPrintDialog`/`QPrinter`) e abrir imagem em aplicativos (`KService`/KIO)

### Impressão (`export_shim.cpp` + `build.rs`)

- `build.rs` detecta `libQt6PrintSupport.so`/`QPrintDialog` e define `SPECTACLE_QT_PRINTSUPPORT` (fallback no-op com mensagem de erro e warning).
- `printImageToPrinter(printer, image)` porta `ExportManager::doPrint`: `QPrinter::HighResolution`, `QPainter::LosslessImageRendering`, `image.scaled(devRect.size(), KeepAspectRatio, SmoothTransformation)`, `moveCenter` e `drawImage`; erro `"Printing failed. The printer failed to initialize."` se `painter.begin` falhar.
- Funções: `print_supported`, `print_to_pdf(image, path)` (QPrinter PdfFormat/HighResolution — valida o caminho QPrinter real), `print_preview(image, w, h)` (mesmo helper de escala/centralização em canvas branco, usado para verificar pixels/proporção), `open_print_dialog(owner, image)` (QPrintDialog assíncrono via `open()`; ao aceitar chama `printImageToPrinter` e invoca `printFinished(bool)` no `ExportManager`; contador para probe), `print_dialog_count`.
- `ExportManager.printImage()` valida imagem/abre o diálogo; `printFinished(success)` limpa/define `lastError` (e mensagem inline de erro no modo GUI). `CaptureWindow::showPrintDialog` em Viewer/Diálogo chama `ExportManager.printImage()`; no overlay aceita a seleção. `ExportMenu` ação `Print…` chama o `ExportManager` via registry do `core_factory`.

### Abrir em aplicativos (`KService` + `KIO::ApplicationLauncherJob`)

- `image_application_names()` usa `KApplicationTrader::queryByMimeType("image/png")` (nomes dos `KService`); `open_with_application(index, url)` cria `KIO::ApplicationLauncherJob(service)` com `AutoHandlingEnabled`, `setUrls({url})` e `start()`; `open_with_dialog(url)` usa `ApplicationLauncherJob()` sem serviço (escolha de aplicativo do KIO). Fallback sem KIO retorna vazio/false.
- `ExportManager.imageApplications()` expõe a lista; `openInApplication(index)` e `openWithDialog()` garantem o arquivo antes de abrir: se `imageSavedNotInTemp` usa `lastImageSaveLocation`; senão calcula o autosave, grava via `exportImage(Save, url)` e então lança o app (comportamento do `ExportMenu.cpp`).
- `ExportMenu` (`menus.rs`) ganhou itens dinâmicos para os apps instalados (`kind = 100 + índice`), além de `Print…` (kind 2 → `printImage`) e `Other Application…` (kind 3 → `openWithDialog`); `core_factory` registra o `ExportManager` para o menu chamar as ações mesmo sem engine QML.

### Evidências F4.5

- `fixtures/spikes/spectacle-qt-export.log`: **77 PASS, 0 FAIL** (novos: `print_support_available`, `print_to_pdf` com `%PDF`, `print_scaled_centered_preview` 64×48 em página 200×200 com barras brancas e centro colorido, `open_print_dialog`, `image_application_list`, `open_with_installed_application` executando de fato um desktop file/script temporário via `ApplicationLauncherJob`, `open_in_application_saves_before_launching`, `open_in_application_reuses_saved_file`).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.5

`EXP-38` (impressão com QPrintDialog/QPrinter alta resolução, escala proporcional/centralizada e erro de inicialização). `EXP-43` fica `[~]`: apps instalados + salvar antes estão implementados e testados de fato; “Other Application…” está ligado ao `ApplicationLauncherJob` sem serviço, mas o diálogo nativo não é exercitado no probe offscreen.

## F4.6 — KDE Purpose (Share) e Drag & Drop do viewer

### Purpose (`export_shim.cpp` + `build.rs` + `menus.rs`)

- `build.rs` detecta `libKF6Purpose.so`/`libKF6PurposeWidgets.so` e headers (`purpose/alternativesmodel.h`, `purpose/menu.h`), define `SPECTACLE_QT_KF6_PURPOSE` e linka as duas bibliotecas (fallback no-op com warning).
- `purpose_available()`, `purpose_plugin_names(url)` (cria `Purpose::AlternativesModel`, `pluginType="Export"`, `inputData={mimeType, urls:[url]}`, coleta `ActionDisplayRole`/`DisplayRole`/`PluginIdRole`), `show_purpose_menu(owner, url)` (cria `Purpose::Menu`, configura o model com `tempSave` URL e MIME via `QMimeDatabase`, `reload()`, conecta `finished` → invoca `shareFinished(int error, QString message)` no owner com `message` ou `output["url"]`, `popup()`), `close_purpose_menu`, contadores/getters para probe.
- `ExportManager.shareImage()` valida imagem, chama `tempSave_impl()` e abre o menu Purpose com a URL temporária; `shareFinished(error, message)` limpa `lastError` em sucesso (0), ignora cancelamento (1) e, para outros erros, define `"There was a problem sharing the image: …"` e empilha mensagem inline `Error`/subtype `Share` no modo GUI.
- `ExportMenu` inclui a ação `Share` somente quando `purpose_available()` e chama o `ExportManager` via `core_factory` (registry).

### Drag & drop do viewer (`export_shim.cpp` + `capture_window.cpp`)

- `spectacle_qt_export_start_drag(windowObject, image, videoMode, url)`:
  - valida a URL, monta `QMimeData` com `setUrls({url})`, `application/x-kde-suggestedfilename` (`QFile::encodeName(fileName)`) e `KUrlMimeData::exportUrlsToPortal` (quando KCoreAddons disponível);
  - imagem: `QPixmap::fromImage`; se largura/altura > 256, `scaled(256, 256, KeepAspectRatio, SmoothTransformation)`;
  - vídeo: ícone `QIcon::fromTheme("video-x-generic").pixmap(64, 64)` com fallback cinza 64×64 quando não há tema (headless);
  - `QDrag::exec(Qt::CopyAction)`; getters registram contagem/URLs/suggested/pixmap para o probe.
- `CaptureWindow::startDrag()` agora faz DnD real no modo Viewer (imagem: `tempSave` + `dragImage` do `ExportManager`; vídeo: `SpectacleCore.videoMode/currentVideo`) em vez de `startSystemMove`; o diálogo continua usando `startSystemMove()` no QML.

### Evidências F4.6

- `fixtures/spikes/spectacle-qt-export.log`: **86 PASS, 0 FAIL** (novos: `purpose_available`, `purpose_plugins_listed` com plugins Purpose reais instalados, `purpose_share_temp_and_mime`, `purpose_share_error_inline`, `purpose_share_cancel_keeps_error`, `purpose_share_success_clears_error`, `viewer_drag_image_temp_url_and_suggested`, `viewer_drag_image_pixmap_scaled_to_256` 640×400→256×160, `viewer_drag_video_url_suggested_and_pixmap`).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.6

`EXP-30` (Share via Purpose com `tempSave`/MIME e erro inline), `EXP-39` (DnD imagem: URL + suggested filename + portal + miniatura ≤256 + `CopyAction`) e `EXP-40` (DnD vídeo: `currentVideo`, ícone/suggested filename).

## F4.7 — QR via Prison (scan automático e mensagens inline)

### Implementação (`build.rs` + `export_shim.cpp` + `export_manager.rs`)

- `build.rs` detecta `libKF6PrisonScanner.so`, `libKF6Prison.so` e headers `Prison/imagescanner.h`/`Prison/barcode.h`, define `SPECTACLE_QT_KF6_PRISON`, linka as bibliotecas e habilita o módulo Qt `Concurrent` (fallback no-op com warning).
- `spectacle_qt_export_qr_available()`, `scan_qr_code(image)` síncrono (para probe/uso direto), `scan_qr_async(image, owner)` (worker via `QtConcurrent::run` + `Prison::ImageScanner::scan`; entrega `qrCodeScanned(QVariant)` enfileirado no `ExportManager`), contador de scans e `make_qr_code(content, size)` usando `Prison::Barcode::create(Prison::QRCode)` (texto ou binário) para os testes offscreen.
- `qr_message_text(content)` reproduz `SpectacleCore.cpp`: texto passa por `toHtmlEscaped()` e pela regex de URLs `http/https/ftp/file` (case-insensitive) substituída por `<a href="…">…</a>`, resultando em `<html>Code found: …</html>`; `QByteArray` resulta em `"Found QR code with binary content."`.
- `ExportManager.scanQRCode()` dispara o scan assíncrono da imagem atual; `ExportManager.setImageFromFile()` dispara automaticamente quando `startMode != Background` (Gui/DBus); `ExportManager.qrCodeScanned(QVariant)` empilha mensagem inline `Positive`/subtype `Scan`, com `data` = payload original (`QString` ou `QByteArray`) e controle `Copy` (habilita o botão “Copy to Clipboard” do `InlineMessageList`). `InlineMessageModel.copyToClipboard` já copia `QString` como `text/plain` e `QByteArray` como `application/octet-stream`.

### Evidências F4.7

- `fixtures/spikes/spectacle-qt-export.log`: **94 PASS, 0 FAIL** (novos: `qr_prison_available`, `qr_text_image_generated`, `qr_text_auto_scan_on_open_gui` com `https://`, `ftp://`, `file://`, HTML escapado e controle Copy, `qr_text_copy_to_clipboard`, `qr_no_auto_scan_in_background`, `qr_binary_auto_scan_on_open_dbus`, `qr_binary_copy_octet_stream`, `qr_scan_qr_code_invokable_after_capture`).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.7

`EXP-35` (scan automático em Gui/DBus ao abrir imagem e via `scanQRCode()` para nova captura; background ignora), `EXP-36` (QR texto com “Code found: …”, URLs linkificadas e cópia) e `EXP-37` (QR binário com mensagem inline e cópia `application/octet-stream`).

## F4.8 — “Other Application…”, notificações de Recording e bridge `autoExportActions`

### Implementação (`build.rs` + `export_shim.cpp` + `export_manager.rs`)

- `build.rs` detecta e linka `KF6KIOWidgets` (`KOpenWithDialog`) junto ao bloco KIO; `spectacle_qt_export_open_with_dialog` abre o `KOpenWithDialog` (`"Choose Application"`, `setSaveNewApplications(true)`) e, ao aceitar, lança o serviço escolhido via `KIO::ApplicationLauncherJob` com `AutoHandlingEnabled`. `ExportManager.openWithDialog()` continua salvando a imagem antes de abrir o diálogo.
- `notifySaved` unifica as notificações pós-salvamento: `newScreenshotSaved` (título = modo de captura) e `recordingSaved` (título = modo de gravação), com variantes de texto para Pictures/Screenshots/Vídeos/Screencasts/outro caminho e CopyPath, link `#select=arquivo`, URL do arquivo e ação padrão `Open` via `OpenUrlJob`. Novas funções: `spectacle_qt_export_notify_recording`, `spectacle_qt_export_last_notification_event` (o notificador de gravação será chamado pelo fluxo de vídeo na F5).
- `ExportManager.autoExportActions(copyImage, copyPath, output, videoMode)` expõe o núcleo puro `spectacle-export::auto_export_actions` combinando `startMode` (Gui/Background/DBus), settings (`autoSaveImage`, `clipboardGroup`) e flags CLI; retorna os bits de `ExportAction`. O main/captura deverá consumir esse invocable na F8.

### Evidências F4.8

- `fixtures/spikes/spectacle-qt-export.log`: **106 PASS, 0 FAIL** na F4.8 (108/0 após a F5.1, com `notification_recording_via_export_manager` e `notification_recording_invalid_mode_rejected`; novos da F4.8: `open_with_dialog_saves_before_launching`, `open_with_dialog_offscreen_dialog` com classe `KOpenWithDialog`/título `Choose Application`, `open_with_dialog_cancel_does_not_launch`, `notification_screenshot_pictures_folder`, `notification_screenshot_custom_path`, `notification_recording_screencasts_folder`, `notification_recording_videos_folder`, `notification_recording_custom_path_copy_path`, `notification_recording_custom_path`, `auto_export_actions_bridge_gui`, `auto_export_actions_bridge_background`, `auto_export_actions_bridge_dbus`).
- Regressões reexecutadas: Overlay 49/0, Pages 63/0, Models 39/0, Selection 32/0, Geometry 33/0, Settings golden; workspace **147 testes**, fmt/clippy limpos.

### Itens da matriz cobertos na F4.8

`EXP-31` (variantes de notificação/inline pós-salvamento), `EXP-43` (apps instalados + “Other Application…” offscreen) e `REC-30` (notificação `recordingSaved` com título por modo, textos e ação Open; o fluxo de gravação que a dispara entra na F5).

## Próximos passos

1. F5 iniciada em `docs/F5-STATUS.md` (F5.1: crate puro `spectacle-record` + notificador `recordingSaved` conectado ao `ExportManager`): continuar por F5.2 (`VideoFormatModel` QML + backend `spectacle-record-kwin`/zbus/PipeWire), F5.3 (exportação de vídeo/notificações/bandeja) e F5.4 (player/Viewer).
2. Integração real do `AnnotationBridge`/`syncExportImage` (substituindo imagem fake no Viewer), consumo do `autoExportActions`, título `Saved` na janela e `allDone` ligado ao `QApplication`/main (F8).
3. Klipper real em Plasma, matriz de exportação ação × modo × formato × caminho local/remoto e testes de pixels contra o C++.
4. Fechar pendências F3 (snapshots visuais, atalhos de janela) e seguir F6–F8.
