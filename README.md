# Spectacle → Rust — Entendimento e Plano de Migração

Este diretório contém o estudo e o plano de migração do **KDE Spectacle** (snapshot C++ 6.8.80) para **Rust**, com paridade de interface e funcionalidades.

## Arquivos

| Arquivo | Conteúdo |
|---|---|
| [`PLANO-MIGRACAO-RUST.md`](PLANO-MIGRACAO-RUST.md) | Documento principal: como o Spectacle funciona, estratégia (Trilha A recomendada + Trilha B 100% Rust), arquitetura alvo, workflow em fases F0–F8 (e F9–F12), testes, riscos, cutover/rollback, critérios de aceite, próximos passos. |
| [`MATRIZ-PARIDADE.md`](MATRIZ-PARIDADE.md) | Checklist vivo com **495 itens** de paridade em 16 seções (CLI, D-Bus, captura, overlay, anotação, exportação, gravação, OCR, UI, Preferências, menus, sistema, config, i18n, pacotes), todos pendentes no início. |
| [`docs/F0-STATUS.md`](docs/F0-STATUS.md) / [`docs/F1-STATUS.md`](docs/F1-STATUS.md) / [`docs/F2-STATUS.md`](docs/F2-STATUS.md) / [`docs/F3-STATUS.md`](docs/F3-STATUS.md) / [`docs/F4-STATUS.md`](docs/F4-STATUS.md) / [`docs/F5-STATUS.md`](docs/F5-STATUS.md) / [`docs/F6-STATUS.md`](docs/F6-STATUS.md) | Status e evidências de cada fase. |
| [`docs/adr/`](docs/adr/) | 13 ADRs (0001–0013). |
| `crates/` | `spectacle-domain` (enums, filename, geometria, motor de seleção), `spectacle-config` (KConfig + migrações), `spectacle-capture` (contratos, orquestração, composição multi-monitor), `spectacle-capture-kwin` (ScreenShot2/3), `spectacle-capture-xcb` (x11rb), `spectacle-export` (núcleo puro de exportação: formatos, nomes, workspace temporário, escrita atômica, `autoExportActions`), `spectacle-record` (núcleo puro de gravação: estados/clock, modos, formatos/encoders/áudio, frame budget e tempo), `spectacle-ocr` (núcleo puro de OCR: status/timeout, catálogo/fallback de idiomas Tesseract, coordenador, mensagens e modelo do submenu Export OCR), `spectacle-annotation` (núcleo puro de anotação: sync debounce 400 ms, catálogo/opções de ferramentas, fontes, zoom), `spectacle-record-kwin` (backend KWin/Wayland: `queryWindowInfo` zbus, protocolo `zkde_screencast_unstable_v1` v3–v5, fila de start e mapeamento do recorder), `spectacle-qt` (ponte CXX-Qt/QML: `Settings`, `Geometry`, `SpectacleCore`/`VideoPlatform`/`ImagePlatform`, `SelectionEditor`/`Selection`, modelos `CaptureModeModel`/`RecordingModeModel`/`VideoFormatModel`/`InlineMessageModel`, menus `QMenu`, `CaptureWindow` multi-tela/Diálogo/Viewer, páginas reais). **337 testes** no workspace. |
| `spikes/` | Spikes F0/F1 executáveis: `cxx-qt-hello`, `cxx-qt-settings`, `kwin-shot`, `screencast-probe`, `menu-shim`. |
| `fixtures/` | Baseline somente leitura (ajuda/versão, D-Bus, .desktop/notifyrc, kcfg, logs dos spikes). |
| `scripts/f0_baseline.sh` | Script reproduzível de coleta do baseline. |

Código-fonte de referência extraído em [`../spectacle-master/`](../spectacle-master/) (291 arquivos, snapshot 6.8.80).

## Resumo da recomendação

- **Trilha A (recomendada):** migrar toda a lógica do Spectacle para Rust (captura, seleção, exportação, gravação, OCR, configuração, CLI, D-Bus, atalhos) mantendo a interface QML/Kirigami existente via **CXX-Qt** e shims C++ mínimos (KQuickImageEditor, KIO, menus/diálogos). Preserva a interface pixel a pixel e as integrações KDE; prazo estimado de 18–24 semanas.
- **Trilha B (se binário 100% Rust sem Qt/KF6 for obrigatório):** depois da paridade da Trilha A, trocar a casca QML por UI nativa Rust (spike obrigatório comparando GPUI Kit 1.1.0, Slint e Iced) e portar o motor de anotação do KQuickImageEditor. Prazo adicional de 12–18 semanas.

## Números verificados do snapshot

- 291 arquivos no total; 87 C++/H (14.516 linhas); 46 QML (4.319 linhas); 3 formulários `.ui`; 58 traduções `.po`.
- 23 opções de CLI (snapshot) + opção legada `-t` no Spectacle 6.8.4 instalado.
- 10 métodos D-Bus no XML (9 implementados no adaptador) + 4 sinais; 9 desktop actions; 10 atalhos globais; 5 eventos de notificação; 4 páginas de Preferências; 13 ferramentas de anotação; 34 placeholders de filename; 32 chaves em 4 grupos do kcfg + preferências de anotação no grupo `[Annotations]` do mesmo `spectaclerc`.
- 1 único arquivo de teste C++ existente (`tests/FilenameTest.cpp`, 6 funções) — daí a ênfase em testes de caracterização e dual-run.

## Achados importantes do ambiente local

- Rust 1.100.1, Qt 6.12.1, KF6 6.33, KQuickImageEditor 0.7.0.1, Tesseract 5.5.5 (datapath com `afr`/`osd` na VPS atual; o OCR faz fallback e persiste a correção).
- O KWin 6.8.4 instalado expõe `org.kde.KWin.ScreenShot2`, mas o snapshot 6.8.80 usa `ScreenShot3`; o plano inclui **fallback ScreenShot2** e a necessidade de um ambiente com KWin compatível para os testes E2E de ScreenShot3.
- O Spectacle 6.8.4 instalado ainda aceita `-t/--transientonly`, removido no snapshot; o plano o trata como alias depreciado por uma versão.

## Status

- [x] Ferramenta identificada e código-fonte analisado
- [x] Entendimento documentado (arquitetura, captura, overlay, anotação, exportação, gravação, OCR, UI, sistema, config)
- [x] Plano de migração e workflow completo
- [x] Matriz de paridade (495 itens)
- [x] F0: workspace Rust + CI + ADRs 0001–0013 + baseline inicial + 4 spikes técnicos aprovados
- [ ] F0: fechar pendências (fixtures visuais/config do oráculo, build 6.8.80, ScreenShot3 E2E, codecs/áudio restantes) — ver `docs/F0-STATUS.md`
- [x] F1: motor de filename, `spectacle-config` (32 campos + 5 migrações `kconf_update`), geometria (`Geometry.cpp`) e spike QML `Settings` + formatter `QLocale` validado — ver `docs/F1-STATUS.md`
- [x] F2 (quase completa): captura KWin ScreenShot2 ao vivo + ScreenShot3, XCB (x11rb), orquestração de modos/atraso/shutter, composição multi-monitor/DPR (`combinedImage` + `subGeometryList` + decisão de escala) e grab real do on-click — ver `docs/F2-STATUS.md`
- [ ] F2 bloqueios de ambiente: E2E de pixels/clique em X11 (sem Xvfb/Xorg) e ScreenShot3 ao vivo (KWin local só tem ScreenShot2)
- [~] F3 (em andamento): `spectacle-qt` com `Settings`, `Geometry`, `SpectacleCore`/`VideoPlatform`/`ImagePlatform`, `SelectionEditor`/`Selection`, modelos `CaptureModeModel`/`RecordingModeModel`/`InlineMessageModel` em Rust; **QML real carregando offscreen**: `CaptureOverlay.qml` (49/0, multi-tela), `DialogPage.qml` e `ViewerPage.qml` (63/0), `Geometry` (33/0), modelos (39/0), seleção (32/0); menus `QMenu` reais, `CaptureWindow` multi-tela com engine QML compartilhado, `allExposed`→`reset`, sync de visibilidade/títulos, `xdg_toplevel` via KWaylandExtras, `screenRemoved`, `[ViewerWindow]` compatível com `KWindowConfig` e fiação plataforma→modelos — ver `docs/F3-STATUS.md`
- [ ] F3 restante: snapshots visuais de UI comparados ao C++ 6.8.80, exclusão de telas fora do recorte da imagem real, atalhos de janela Esc/Ctrl+N/Help e diálogos/aplicação da F4+
- [~] F4 (em andamento): crate puro `spectacle-export` (**37 testes**) + ponte Qt real `export_shim`/`ExportManager` no `spectacle-qt` (`QImageWriter` Quality/Compression + `scaledImageFromSubGeometry`, QFileDialog Save As, KSystemClipboard assíncrono, Save/SaveAs/CopyImage/CopyPath, KIO remoto List/Mkpath/FileCopy, `KRecentDocument`, abrir pasta padrão, PostScreenshotCopyLocation, KNotification background/DBus com variantes Pictures/Screenshots/Vídeos/Screencasts/CopyPath e `recordingSaved`, QEventLoopLocker/250 ms/noNotify, quitAfterSaveCopyExport, impressão QPrinter/QPrintDialog/pdf/preview, abrir em apps instalados via KService/ApplicationLauncherJob e “Other Application…” via KOpenWithDialog offscreen, Purpose Share/tempSave/MIME/erro inline, DnD imagem/vídeo com URL/suggested/miniatura, QR via PrisonScanner com texto linkificado/cópia e binário octet-stream, bridge `autoExportActions`, notificador `recordingSaved` via `ExportManager`, mensagens inline de salvar/copiar/erro, slots do Viewer ligados); probe `export_probe` **108/0** — ver `docs/F4-STATUS.md`
- [ ] F4 restante: Klipper real em Plasma, fluxo real de gravação (F5) consumindo `notifyRecording`/`recordingSaved`, `allDone` ligado ao `QApplication`/main e `autoExportActions` integrado aos modos de início no main (F8)
- [~] F5 (em andamento): F5.1 `spectacle-record` (**38 testes**); F5.2 `VideoFormatModel` QML + `spectacle-record-kwin` (**42 testes**); F5.3 Recorder real KPipeWire, runtime integrado ao `VideoPlatform`/`SpectacleCore`/QML e `tempVideoUrl`/`exportVideo`; F5.4 Viewer/RecordingView em modo vídeo (player WebM/MP4 com seek/play/pause e GIF/WebP `AnimatedImage`), ações Copy Location/Save As de vídeo no `CaptureWindow` e `autoExportActions|Save` no `recordingSaved` — `export_probe` **130/0**, `pages_probe` **78/0**; ver `docs/F5-STATUS.md`
- [ ] F5 restante: validação ao vivo KWin→PipeWire, ícones animados da bandeja, locker de gravação, X11/Null, overlay Region, parciais REC-05/08/16/17/38 e flags CLI no `exportRecordedVideo`
- [~] F6 (quase completa): F6.1 crates puros `spectacle-ocr` (**70 testes**) e `spectacle-annotation` (**33 testes**); Tesseract real (worker, `ocrAvailable`/`ocrStatus`, catálogo/fallback persistido no `spectaclerc`, reconhecimento "HELLO WORLD", clipboard, inline messages, notificação `ocrTextExtracted` + temp file + keepalive + ação "Open in Text Editor" com ativação/KIO, idioma avulso com restauração, timeout/erro/processing/sem screenshot/engine indisponível/vídeo, botão Extract Text no viewer/overlay, `syncExportImage` antes do OCR); `AnnotationBridge`/KQuickImageEditor real (debounce 400 ms + `logicalXY` → `ExportManager`, `syncExportImage`, nova captura, `cropCanvas`, toolbar/opções/undo/redo/zoom puro). F6.2: diálogos `showFontDialog`/`showColorDialog` e menu Export > "Extract Text by Language". F6.3: fluxo OCR overlay/aceite automático com `cropCanvas`+`autoExportActions` e Preferências → General → OCR (`OcrPreferencesDialog.qml` + `OcrPreferences` + `LanguageSelector` 1–4/limite/default/Processing/Defaults-Apply-Cancel, tooltips, indisponível, suspensão do sync, persistência `closeAfterOcr`/`ocrLanguages`). F6.4: aceite de região não-OCR recortando o `AnnotationDocument` compartilhado com anotações antes de exportar (`cropCanvas`→`autoExportActions`→viewer `Unsaved*`), `editExistingImage`/`editExistingUrl` (`-E` abre imagem existente no viewer em modo anotação com título do arquivo; nova captura limpa URL/estado), persistência `[Annotations]` entre sessões via `AnnotationConfig`/KConfig no mesmo `spectaclerc` (save Rust preserva o grupo; processo novo relê) e Freehand real (ANN-09) — `ocr_probe` **63/0**, `annotation_probe` **55/0**, `spectacle-config` **29 testes**, `spectacle-export` **39 testes**; ver `docs/F6-STATUS.md`. Matriz: **146/495 verdes** (OCR 28/28, ANN 21/40, SET 4/33, REC 27/38, SYS 3/25)
- [ ] F6 restante: itens ANN pendentes/parciais (ANN-06/07/08/10–18/30–36), gravação de região no aceite de vídeo e F5 parciais/F7/F8
