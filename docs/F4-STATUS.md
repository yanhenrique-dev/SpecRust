# F4 — Status (início): núcleo de exportação em Rust (`spectacle-export`)

- **Data:** 2026-12-26
- **Escopo iniciado:** criação do crate puro `crates/spectacle-export` (`#![forbid(unsafe_code)]`), sem Qt/IO de UI, com as decisões de exportação portadas de `src/ExportManager.cpp` e `SpectacleCore::autoExportActions()` do snapshot C++.
- **Situação:** o núcleo puro já cobre formatos/sufixos, qualidade/compressão, nomes automáticos/auto-incremento, workspace temporário com lockfile, escrita local atômica, códigos de erro, `autoExportActions` e o estado/plano de `ExportManager`. A ponte Qt (`QImageWriter`, `QFileDialog`, `KSystemClipboard`/KIO/Purpose/impressão) e a integração no `SpectacleCore`/UI ainda não foram feitas.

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

## Próximos passos da F4

1. Shim Qt de encode (`QImageWriter` por sufixo, `Quality`/`Compression`, `scaledImageFromSubGeometry` antes de escrever) + `spectacle-export` bridge CXX-Qt.
2. `ExportManager` real na casca: Save/SaveAs (QFileDialog + filtros MIME), CopyImage/CopyPath (KSystemClipboard/Klipper/MIMEData), mensagens inline/notificações, recentes, atualização de `lastImageSave*`.
3. KIO remoto, Purpose/Share, impressão (`QPrintDialog`/`QPrinter`), DnD do viewer, QR (Prison) e `autoExportActions` ligado ao `SpectacleCore`/modos de início.
4. Matriz de exportação ação × modo × formato × caminho local/remoto e testes de pixels contra o C++.
