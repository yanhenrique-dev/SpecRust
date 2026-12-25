# F3 — Status (início): casca QML/CXX-Qt, `Settings` e `SelectionEditor`/`Selection`

- **Data:** 2026-12-25
- **Escopo iniciado:** promoção do spike `cxx-qt-settings` para o crate `crates/spectacle-qt` (módulo QML `org.kde.spectacle.private`), com `Settings`, `Geometry`, `SpectacleCore`/`VideoPlatform`, `SelectionEditor` e `Selection`, sobre um motor puro de seleção em `spectacle-domain::selection`.
- **Situação (F3.5):** overlay/diálogo/viewer reais offscreen (Overlay **49/0**, Pages **63/0**, Models **39/0** incluindo a fiação plataforma→modelos), `Geometry` completo (**33/0**), i18n KF6 real via `KLocalizedQmlContext` quando disponível (fallback mínimo no CI), menus reais em `QMenu` (shim + `Menus.rs`), `CaptureWindow` multi-tela com engine QML compartilhado, `[ViewerWindow]` compatível com `KWindowConfig`, atalhos/paleta/tamanhos. Ainda faltam snapshots visuais comparados ao C++, exclusão de telas fora da imagem quando a captura real existir, e a lógica de aplicação (F4+).

## Crates e arquivos

### `crates/spectacle-qt` (CXX-Qt 0.10 + Qt 6.12.1)

- `Cargo.toml`, `build.rs`: `CxxQtBuilder::new_qml_module(QmlModule::new("org.kde.spectacle.private"))` com `qml/SettingsHarness.qml` e `qml/SelectionHarness.qml`; módulos Qt `Quick` e `QuickControls2`.
- `qlocale_shim.h/.cpp`: `qt_format_date_token` via `QLocale::system()` (reaproveitado do spike F1).
- `selection_factory.h/.cpp`: cria/destrói o QObject `Selection` em C++ (ponteiro opaco como `std::size_t`; o `SelectionEditorRust` libera no `Drop`).
- `src/config.rs`: `thread_local` com `SettingsStore` compartilhado entre `Settings` e `SelectionEditor`; caminho `SPECTACLE_CONFIG` ou `$XDG_CONFIG_HOME/spectaclerc`; conversões de enums/rect para QML; snapshot de `SelectionSettings`.
- `src/settings.rs`: singleton QML `Settings`:
  - 19 propriedades: `autoSaveImage`, `includePointer`, `includeDecorations`, `includeShadow`, `useLightMaskColor`, `useReleaseToCapture`, `quitAfterSaveCopyExport`, `captureOnClick`, `captureDelay`, `captureMode`, `showMagnifier`, `rememberSelectionRect`, `selectionRect`, `imageFilenameTemplate`, `filenamePreview`, `videoIncludePointer`, `videoRecordSystemAudio`, `videoRecordMicrophone`, `preferredVideoFormat`.
  - Setters customizados (`WRITE = write_*`): atualizam o `SettingsStore` e a propriedade/notify imediatamente; `showMagnifier`/`rememberSelectionRect` expõem os enums do kcfg (`ShowMagnifierNever/Always/ShiftHeld`, `Never/Always/UntilClosed`).
  - Invokables: `saveNow()` (escrita atômica 0600 via `spectacle-config`), `previewForAt(template, msecs)` (preview determinístico).
  - `filenamePreview` usa `format_filename` + `QLocale::system()` com timestamp UTC atual; título `Spectacle`.
- `src/selection.rs`: singleton QML `SelectionEditor`, QObject `Selection` (`QML_UNCREATABLE`) e enum `Location` (`None, FollowMouse, TopLeft, Top, TopRight, Left, Inside, Right, BottomLeft, Bottom, BottomRight`; `FollowMouse` = 1 é o alias de `Outside` usado pelo QML).
  - Propriedades de `Selection`: `x/y/width/height/left/top/right/bottom/horizontalCenter/verticalCenter/rect/size/empty` (somente leitura no QML, com notify; `rectChanged` alimenta `Connections`).
  - Propriedades de `SelectionEditor`: `selection` (ponteiro `Selection*`), `devicePixelRatio`, `screensRect`, `dragLocation`, `handlesRect`, `mousePosition`, `showMagnifier`, `magnifierLocation`.
  - Sinal `accepted(QRectF rect, int actions)`.
  - Invokables de entrada (coordenadas lógicas globais): `configureScreens`, `reset`, `forceReleaseCapture`, `acceptSelection`, `hoverMove`, `mousePress`, `mouseMove`, `mouseRelease`, `mouseDoubleClick`, `keyPress`, `keyRelease`, `setSelectionRect`, `cursorShape`.
- **4 testes unitários** (`preview_for` com tokens de data/QLocale, timestamp inválido, round-trips de enums/rect para QML).
- Exemplo `examples/qt_bridge_probe.rs`: carrega um harness QML do módulo em `QT_QPA_PLATFORM=offscreen`.

### `spectacle-domain::selection` (motor puro, sem Qt)

Arquivo `crates/spectacle-domain/src/selection.rs` (`#![forbid(unsafe_code)]`):

- `Location`, `MouseButton`, `Key`, `Modifiers`, `CursorShape` (com `qt_value()`), `ShowMagnifierMode`, `RememberSelectionRect`, `SelectionSettings`.
- `SelectionEngine`: porte de `Selection.cpp` + `SelectionEditor.cpp`:
  - setters de `Selection` com normalização/clipping em `screensRect` (`set_x/y/width/height/left/top/right/bottom/horizontal_center/vertical_center/move_to/set_rect`);
  - `update_handle_positions` (8 alças, raio 9 mouse/12 toque, espaçamento mínimo 20, mínimo 4×raio+2×20, deslocamento para dentro quando perto da borda da tela), `handles_rect`;
  - `mouse_location` (elipses das alças, faixas de borda somente com ≥100×100, dentro/fora);
  - `mouse_press/move/release`: criação arrastando fora em qualquer direção, mover dentro limitado a `screensRect`, redimensionar cantos (canto oposto fixo) e bordas (eixo oposto preservado), botão direito limpa, release-to-capture/force-release;
  - duplo clique esquerdo aceita dentro ou seleção vazia; Enter/Return aceita;
  - setas: mover (15 px lógicos ou `dprRound`; Shift = 1 pixel físico), Alt+setas redimensiona com `rect_adjusted_visually`, teclas combinadas (Left+Up = diagonal), desabilitadas durante arraste;
  - lupa: modos Never/Always/ShiftHeld, localização válida (≠ None/Inside), FollowMouse;
  - `accept_selection`: seleção vazia → `screensRect`; `Always` → `toAlignedRect` (floor/ceil) lembrado;
  - `reset`: `Never` limpa, `Always` aplica a região lembrada (clip + dimensões negativas viram zero), `UntilClosed` mantém;
  - cursor por localização (cruz, resize diagonal/vertical/horizontal, mão aberta/fechada).
- **12 testes** (total de `spectacle-domain`: **40 testes**), incluindo redimensionamento de cantos e das quatro bordas, toque, cursor e regras de memória da seleção.

## F3.2 — Geometry QML, CaptureOverlay real e eventFilter C++

### `crates/spectacle-qt/src/geometry.rs` (singleton QML `Geometry`)

- Porte de `src/Geometry.cpp` sobre `spectacle-domain::geometry`; sobrecargas QML via mesmo `cxx_name` (Rust usa nomes distintos): `rectIntersects` (2 e 5 args), `rectContains` (2/3/5 args), `rectBounded(x,y,w,h,bounds)`, `ellipseContains` (2 e 6 args), `rectNormalized` (rect / x,y,w,h), `dprRound` (valor / ponto), `dprCeil`, `dprFloor`, `dpx`, `mapFromPlatformValue/Point/Rect`, `mapToPlatformValue/Point/Rect`, `rawSize`, `rectAdjusted`, `rectAdjustedVisually`, `rectScaled`, `rectIntersected`, `rectClipped`.
- Plataforma detectada por `QT_QPA_PLATFORM`/sessão: offscreen/Wayland = identidade; X11 divide/multiplica a posição por DPR (como `KWindowSystem::isPlatformX11/Wayland`).
- `qml/GeometryHarness.qml`: **23 PASS, 0 FAIL** (`fixtures/spikes/spectacle-qt-geometry.log`).

### `crates/spectacle-qt/src/core.rs` (`SpectacleCore`, `VideoPlatform`)

- `SpectacleCore` singleton mínimo: `videoMode`, `ocrAvailable`, `ocrStatus`, `videoPlatform` (`CONSTANT`), `annotationDocument` (`QVariant`, writable), `startOcrExtraction()`.
- `VideoPlatform` (`QML_UNCREATABLE`, criado em `core_factory.cpp`): `isRecording`, `supportedRecordingModes`, `supportedFormats`, `recordingState`, `recordedTime`, `formatSupportsAudio()`, enum `RecordingMode` (`NoRecordingModes` usado pelo overlay).
- O `AnnotationDocument` real do KQuickImageEditor é criado por um prelude QML no `CaptureWindow` e atribuído a `SpectacleCore.annotationDocument` (validado no selftest: `annotation_document_bound`, `annotation_editor_loaded`).

### QMLs reais portados para `crates/spectacle-qt/qml/`

Copiados verbatim de `../spectacle-master/src/Gui/` (28 arquivos): `CaptureOverlay.qml`, `AnimatedLoader.qml`, `AnnotationEditor.qml`, `AnnotationsToolBarContents.qml`, `AnnotationOptionsToolBarContents.qml`, `TextContextMenuConnection.qml`, `Handle.qml`, `Magnifier.qml`, `DashedOutline.qml`, `Outline.qml`, `SizeLabel.qml`, `FloatingBackground.qml`, `FloatingToolBar.qml`, `ButtonGrid.qml`, `TtToolButton.qml`, `UndoRedoGroup.qml`, `QmlUtils.qml` (singleton), `AcceptAction.qml`, `CancelAction.qml`, `SaveAction.qml`, `SaveAsAction.qml`, `CopyImageAction.qml`, `OcrAction.qml`, `RecordAction.qml`, `ExportMenuButton.qml`, `OptionsMenuButton.qml`, `ScreenshotModeMenuButton.qml`, `RecordingModeMenuButton.qml`.

Stubs F3 apenas para singletons de menu/texto (não são o overlay): `ExportMenu.qml`, `OptionsMenu.qml`, `HelpMenu.qml`, `ScreenshotModeMenu.qml`, `RecordingModeMenu.qml`, `TextContextMenu.qml` (`pragma Singleton`, `visible: false`, `popup()` loga `MENU_STUB_POPUP`), registrados com `QmlFile::singleton(true)`. `QmlUtils.qml` também é registrado como singleton.

### `crates/spectacle-qt/capture_window.h/.cpp` (CaptureWindow mínimo + eventFilter)

- `CaptureWindow : QQuickView`: engine próprio + `I18nContext` mínimo (i18n/i18nc/xi18n/xi18nc/i18np/i18ncp devolvendo o texto fonte com `%1..%n` substituídos; sem KF6/ki18n ainda), contexto filho com `contextWindow` = janela e `setContextObject(this)` (como `SpectacleWindow`), geometria da tela primária e prelude QML do `AnnotationDocument`.
- Superfície QML usada pelo overlay: `annotating`, `logicalX/Y`, `screenToFollow`, `maxDevicePixelRatio`, `captureWindows` (lista com a própria janela), `dprRound` (valor/ponto), `dprCeil`, `dprFloor`, `baseFileName`; slots `accept`, `cancel`, `save`, `saveAs`, `copyImage`, `copyLocation`, `showPreferencesDialog`, `showColorDialog`, `showPrintDialog`.
- Carga do overlay via `QQmlComponent` + `m_context` + `createWithInitialProperties` + `setContent` (para o contexto valer, como em `SpectacleWindow::setSource`); `configureScreens(0,0,tela,dpr)` + `reset()` no `SelectionEditor`; conexão do sinal `accepted`; `eventFilter` instalado no `rootObject()`.
- `eventFilter` (porta de `SelectionEditor::eventFilter`): `dprRound(scenePosition)` + `mapSceneToLogicalGlobalPoint` (`window->position()` mapeado por plataforma) e encaminhamento a `hoverMove`, `mousePress` (`synthesized` = `source != MouseEventNotSynthesized`, ativa raio de toque), `mouseMove`, `mouseRelease`, `mouseDoubleClick`, `keyPress` (Shift/Alt), `keyRelease`; aplica `item->setCursor(editor->cursorShape())`; foca o item em press de esquerdo/direito.

### Selftest do overlay (`overlay_selftest.cpp` + `src/overlay.rs` + `examples/overlay_probe.rs`)

Comando:
```bash
: > .tmp/spectacle-qt/overlay-spectaclerc
QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
SPECTACLE_CONFIG=.tmp/spectacle-qt/overlay-spectaclerc \
cargo run -q -p spectacle-qt --example overlay_probe
```

Evidência (`fixtures/spikes/spectacle-qt-overlay.log`): **35 PASS, 0 FAIL**, sem `ReferenceError`/`TypeError`/warnings QML:
- `load_overlay`, singleton `SelectionEditor`, `screensRect` 800×800 (offscreen), `viewportRect` igual à tela, seleção vazia, `rawSelectionSize` inicial 800×800;
- `annotation_document_bound` (AnnotationDocument real do KQuickImageEditor), `annotation_editor_loaded`, `annotation_editor_viewport_type`;
- QML real instanciado: ≥8 `Handle`, `DashedOutline`, ≥2 `FloatingToolBar`, ≥4 `ToolButton`, `ButtonGrid`, `AnnotationsToolBarContents`, `UndoRedoGroup`; após selecionar: toolbar finalizadora + segundo `ButtonGrid` e `DashedOutline` visível;
- eventos sintéticos pelo eventFilter: press/move/release fora cria seleção (100,100,201,151), `handlesRect` (91,91,219,169), `rawSelectionSize` QML 201×151; release não aceita; hover dentro → cursor 17 (OpenHand) e `QQuickItem` com `Qt::OpenHandCursor`;
- teclado: Left → x=85; Shift+Left → x=84 com lupa visível; soltar Shift oculta lupa; Return emite `accepted` com (84,100,201,151) capturado pelo `CaptureWindow`;
- botão direito limpa; duplo clique com seleção vazia aceita `screensRect` (800×800); `CaptureWindow.accept()` chama `acceptSelection()` e aceita (50,60,70,80).

### Verificação do workspace

```text
cargo test --workspace  → 110 testes passando (F3.5; selftests QML são exemplos)
cargo clippy --workspace --all-targets -- -D warnings → limpo
cargo fmt --all -- --check → limpo
Harnesses offscreen: Settings (golden F1) · Selection 32/0 · Geometry 23/0 · Overlay 35/0
```

## F3.3 — Modelos QML, ImagePlatform fake, DialogPage e ViewerPage reais

### Modelos `QAbstractListModel` em Rust (`src/capture_mode_model.rs`, `src/recording_mode_model.rs`, `src/inline_message_model.rs`)

- Base `QAbstractListModel` via CXX-Qt (`#[base = QAbstractListModel]`, `#[cxx_override] rowCount/data/roleNames`, `#[inherit] beginResetModel/endResetModel`) — mesmo padrão do exemplo oficial `todo_app` do CXX-Qt.
- `CaptureModeModel` (singleton): roles `display` (0), `captureMode` (257), `shortcuts` (258); `build_capture_items(modes)` porta de `setGrabModes` (ordem RectangularRegion, AllScreens/FullScreen, AllScreensScaled, CurrentScreen, ActiveWindow, WindowUnderCursor; rótulo All Screens só com CurrentScreen); `setGrabModes` com reset + `count`; invokables `indexOfCaptureMode/displayAt/captureModeAt/shortcutsAt`. Atalhos globais (KGlobalAccel/`ShortcutActions`) ainda vazios.
- `RecordingModeModel` (singleton): roles `display`/`recordingMode` (257); ordem Region, Screen, Window com bit flags reais (4/1/2); `setRecordingModes` com reset.
- `InlineMessageModel` (singleton): roles `text`/`data`/`type`/`subtype`/`controls`/`behaviors` (0/257–261); enums `Type`, `SubType`, `Control`, `Behavior` com valores do C++ (OpenContainingFolder=1, Copy=2, Busy=4, Timeout=1, Delay=2); `pushMessage(text,data,type,subtype,controls,behaviors)` com as regras de substituição de `push()` (mesmo subtipo não-genérico, genérico de informação, duplicata exata), `pop(row)` (-1 = último), `clear()`, `copyToClipboard`/`openContainingFolder` ainda no-op (KIO/KSystemClipboard entram na F4/F7). Usa reset do modelo em vez de insert/remove finos.
- `ImagePlatform` virou singleton QML fake (`supportedGrabModes`/`supportedShutterModes` com notify + invokable `setFakeModes`); os enums de `VideoPlatform` usam valores reais de bit flag (`Screen=1, Window=2, Region=4`, `WebM_VP9=1, MP4_H264=2, WebP=4, Gif=8`, com variantes reservadas para fechar as potências em enums CXX-Qt sequenciais).
- `SpectacleCore` estendido: `captureTimeRemaining`, `captureProgress`, `recordedTime` (QString), `currentVideo` (QUrl), invokables `cancelScreenshot`, `takeNewScreenshot`, `startRecording(mode,withPointer)`, `finishRecording`, `timeFromMilliseconds` (formato `mm:ss`/`hh:mm:ss`, sem KFormat). `VideoPlatform` ganhou `formatForPath`.
- **7 testes unitários novos** em `spectacle-qt` (total do crate: 12, incluindo o teste de encoding de menus; workspace: **110 testes**): linhas/labels dos modelos, filtros por bitmask, regras de substituição de mensagens inline, duração formatada.

### QMLs reais adicionais em `crates/spectacle-qt/qml/`

Copiados verbatim de `src/Gui/`: `EmptyPage.qml`, `InlineMessageList.qml`, `CaptureModeButtonsColumn.qml`, `CaptureSettingsColumn.qml`, `DelaySpinBox.qml`, `RecordingModeButtonsColumn.qml`, `RecordingSettingsColumn.qml`, `DialogPage.qml`, `ViewerPage.qml`, `ScreenshotView.qml`, `RecordingView.qml`, `CopyLocationAction.qml`, `EditAction.qml` (13 arquivos; total portado: 41 + 6 stubs de menu + 4 harnesses).

### `CaptureWindow::loadDialog/loadViewer` (`capture_window.h/.cpp`)

- Refatoração: `loadPage(qmlFile, captureEvents, annotating)` compartilhado por `loadOverlay/loadDialog/loadViewer`; `startDrag()`/`startSystemMove()` via `QWindow` (usados por `DialogPage.qml`/`ScreenshotView.qml`/`RecordingView.qml`).
- O prelude gera uma imagem PNG fake 640×400 em `QDir::tempPath()/spectacle-qt-f3-fake-640x400.png` (se ausente) e chama `doc.setBaseImage(path)`, então `canvasRect`/`imageDpr` são reais para o `ScreenshotView` (zoom/fit) sem capturar a tela.

### Evidências offscreen (`fixtures/spikes/spectacle-qt-models.log` e `spectacle-qt-pages.log`)

- `ModelsHarness.qml` (**35 PASS, 0 FAIL**): fake modes (grab=79, shutter=3, recording=7, formatos), enums de `ImagePlatform`/`VideoPlatform`, `formatSupportsAudio`/`formatForPath`; `CaptureModeModel` (count=5, linhas, `indexOfCaptureMode`, `setGrabModes(65)` → `Full Screen` sem CurrentScreen, restaura 79), `RecordingModeModel` (Region/Screen/Window, `setRecordingModes(0/3/7)`), `InlineMessageModel` (push, substituição por subtipo e por genérico-info, dedupe exata, `InlineMessageList.count` acompanhando, pop/clear), `timeFromMilliseconds`, defaults do core. Inclui as colunas reais `CaptureModeButtonsColumn`/`RecordingModeButtonsColumn` instanciadas diretamente.
- `pages_probe` (`pages_selftest.cpp`, **36 PASS, 0 FAIL**), carregando as páginas reais via `CaptureWindow`:
  - DialogPage: carga, tamanho implícito, títulos `Take a Screenshot:`/`Options`, botões Configure/Help, textos de checkboxes+tooltips, 5 `DelayButton` + `DelaySpinBox`, binding `Settings.includePointer ↔ checkbox`, `captureDelay=1.5 → SpinBox 150`, visibilidade de `Capture on click` via `ImagePlatform.setFakeModes` (3 → visível, 1 → oculta, 3 → visível);
  - aba Recording (`currentIndex=1`): textos `Make a Recording:`/`Options`/`Record system audio`/`Record microphone`, botões dos 3 modos, áudio habilitado para WebM, desabilitado para WebP com `InlineMessage` de formato sem áudio visível, restaurado ao voltar para WebM;
  - ViewerPage: carga, `AnnotationDocument` com `canvasRect` 640×400 (imagem fake), estado `normal`, tamanhos mínimos > 0, `ScreenshotView`+`AnnotationEditor`+`CropTool`, `InlineMessageList`, textos Save/Save As…/Copy/Copy Location/Edit…/Export, zoom (`fitZoom/minZoom/maxZoom/currentZoom` > 0), transição para `annotating` (barra de anotações presente) e retorno a `normal`.
- Regressões: Selection **32/0**, Geometry **23/0**, Settings (golden F1), Overlay **35/0** — todos reexecutados após as mudanças.
- **Achado de teste:** delegates de `Repeater` são `childItems` do item, não filhos `QObject` — os helpers do selftest percorrem as duas árvores (sem isso, `DelayButton` contava 0 mesmo com os botões criados).

## F3.4 — Geometry completo, QMLs de opção, i18n KF6 e CaptureWindow completado

### `Geometry` completo (`src/geometry.rs` + `screens_shim.h/.cpp`)

- Novos invokables: `logicalScreensRect()`/`platformUnifiedRect()` (união de `QGuiApplication::screens()` via shim C++ mínimo, com mapeamento de plataforma como `Geometry.cpp`), `isEmpty` (w,h / `QSizeF` / `QRectF`), `isNull` (idem) e `rectContainsValue(rect, valor, orientations)` — nome extra para não colidir com `rectContains(rect, x, y)` no QML; `orientations` usa 1=Horizontal, 2=Vertical.
- `GeometryHarness.qml`: **33 PASS, 0 FAIL** (`fixtures/spikes/spectacle-qt-geometry.log`), incluindo as 10 checagens novas.

### QMLs restantes portados

Verbatim de `src/Gui/`: `CaptureOptions.qml`, `RecordOptions.qml`, `ShortcutsTextBox.qml`, `NewScreenshotToolButton.qml`, `HelpMenuButton.qml` (registrados no CMake upstream, sem uso nos fluxos atuais do snapshot, mas parte do módulo). Novo `qml/OptionsHarness.qml` os instancia juntos; o selftest de páginas ganhou a seção `options_*` (6 checagens: carga, `CaptureOptions`, `RecordOptions`, `ShortcutsTextBox` com `Take Screenshot:`/`Escape`, `NewScreenshotToolButton`, `HelpMenuButton`) — **Pages agora 42/0**.

### i18n KF6 real (`capture_window.cpp` + detecção no `build.rs`)

- Quando `/usr/lib/libKF6I18nQml.so` e o header estão presentes (ambiente local), o build define `SPECTACLE_QT_KF6_I18N`, inclui `/usr/include/KF6{,/KI18nQml,/KI18n}` e `/usr/include/qt6/QtQmlIntegration`, e linka `KF6I18nQml`/`KF6I18n`. O `CaptureWindow` então usa `KLocalizedQmlContext` como contexto do engine (com `setContextForObject`, como `SpectacleCore.cpp`) e `KLocalizedString::setApplicationDomain("spectacle")` uma única vez.
- Sem KF6 (ex.: CI Ubuntu), o build emite `cargo:warning` e usa o `I18nContext` mínimo anterior. Os probes de overlay/páginas/modelos rodam com `LC_ALL=C` para textos-fonte determinísticos; o harness `SettingsHarness` (sem contexto i18n) mantém `pt_BR` para o golden `QLocale`.

### `CaptureWindow` completado (`capture_window.h/.cpp`)

- Flags: `Qt::Window | FramelessWindowHint | NoDropShadowWindowHint | ExpandedClientAreaHint` (Qt ≥ 6.12; `MaximizeUsingFullscreenGeometryHint` nas versões anteriores, via guarda `QT_VERSION`).
- Atalhos `QShortcut` como no C++: Save/SaveAs/Copy/Print → `save/saveAs/copyImage/showPrintDialog`; ações com bits reais de `ExportManager::Actions` (`Save|UserAction`=17, `SaveAs|UserAction`=18, `CopyImage|UserAction`=20, `Save|CopyPath|UserAction`=25).
- `loadDialog`: cor `QPalette::Window` + tamanho fixo = tamanho implícito do root (uma vez, na carga). `loadViewer`: cor `QPalette::Base` + `setMinimumSize` a partir de `minimumWidth/minimumHeight` do root.

### Evidências

Overlay **49/0**, Pages **63/0**, Models **39/0**, Geometry **33/0**, Selection **32/0**, Settings golden F1 — todos reexecutados com o binário final (`ldd` confirma `libKF6I18nQml.so.6`/`libKF6I18n.so.6` e `libKF6WindowSystem.so.6` nos exemplos). Workspace: **110 testes**, clippy/fmt limpos.

## F3.5 — CaptureWindow multi-tela, `[ViewerWindow]` e fiação dos modelos

### Engine QML compartilhado e `AnnotationDocument` único

- Todos os `CaptureWindow`/páginas usam um `QQmlEngine` compartilhado (`sharedQmlEngine()`, com `KLocalizedQmlContext`/`I18nContext` único), como o engine único do `SpectacleCore` no C++; isso garante que `SelectionEditor`, `Settings` e `SpectacleCore` sejam de fato singletons entre as janelas da captura.
- O prelude do `AnnotationDocument` é criado uma única vez (parent = engine) e reutilizado; antes cada janela criava um documento próprio e, com o engine compartilhado, a destruição de uma janela zerava `SpectacleCore.annotationDocument` das demais (gerando TypeErrors no QML).

### `CaptureWindow` multi-tela (`capture_window.h/.cpp`)

- `CaptureWindow(QScreen *screen = nullptr, QWindow *parent = nullptr)` (o construtor padrão usa a tela primária); lista estática `CaptureWindow::instances()` e propriedade QML `captureWindows` com todas as janelas de captura registradas (registro no `loadOverlay`, remoção no destrutor).
- Flags do overlay: `Qt::Window | FramelessWindowHint | NoDropShadowWindowHint | ExpandedClientAreaHint` (Qt ≥ 6.12; `MaximizeUsingFullscreenGeometryHint` nas versões anteriores) + `setWindowStates(Qt::WindowFullScreen)`; `syncGeometryWithScreen()` reage a `QScreen::geometryChanged`/`physicalDotsPerInchChanged`, `QWindow::screenChanged` e `screensRectChanged`.
- `xdg_toplevel` = `region-editor` via `KWaylandExtras::setXdgToplevelTag()` quando `KF6WindowSystem` está disponível no build (`SPECTACLE_QT_KF6_WINDOWSYSTEM`, detectado no `build.rs` com fallback no-op + `cargo:warning`).
- `exposeEvent`/`showEvent`: quando **todas** as `CaptureWindow` estão expostas, atualiza `s_maxDevicePixelRatio` (notificando `maxDevicePixelRatioChanged`), aplica a união dos geometries mapeados por DPR ao `SelectionEditor` (`configureScreens`) e chama `reset()` uma vez por sessão de captura (`s_resetPending`), emitindo `allExposed` em todas as janelas. `reset()` com `rememberSelectionRect` = `Never` limpa a seleção; `Always`/`UntilClosed` preservam as regras já portadas.
- Sincronização entre janelas: `visibilityChanged` sincroniza a visibilidade de todas as `CaptureWindow` (com guarda de reentrância), `setVisibilityForAll(visibility)` aplica o estado a todas; `setTitleForAll(preset, fileName)` sincroniza títulos (`Default`, `Timer`, `Unsaved` = `Unsaved*`, `Saved`, `Modified`, `Previous`) e `loadOverlay` define `Unsaved*` com restauração do título anterior; `closeAll()` fecha todas.
- `QGuiApplication::screenRemoved` chama `handleScreenRemoved(screen)`: a janela daquela tela sai de `instances()` e é fechada sem crash (a exclusão de telas fora da imagem capturada depende da captura real da F4).
- Diálogo (`DialogPage`): tamanho fixo mínimo = máximo = tamanho implícito do root, atualizado reativamente em `implicitWidthChanged`/`implicitHeightChanged`; fundo `QPalette::Window`.
- Viewer (`ViewerPage`): `updateMinimumSize()` aplica `minimumWidth/minimumHeight` do root (e reage a `minimumWidthChanged`/`minimumHeightChanged`), `resizeEvent` sincroniza o root com o tamanho da janela, fundo `QPalette::Base` atualizado em `ApplicationPaletteChange`.
- `[ViewerWindow]`: `config.rs` lê/grava as mesmas chaves do `KWindowConfig` 6.33 (`"<L>x<A> screen: Width/Height"`, ex.: `800x800 screen: Width=704`), preservando os demais grupos/chaves; leitura aceita fallback `Width`/`Height` sem prefixo. O tamanho é restaurado no `loadViewer()` e salvo em `Hide`/`Close` do modo Viewer. Um probe C++ com `KWindowConfig` leu o arquivo gravado pelo Rust e restaurou `704×560` (`fixtures/spikes/kwindowconfig-viewerwindow.log`), confirmando a compatibilidade (o arquivo de exemplo do C++ tem `800x600 screen: Height=570`).
- `showFontDialog()` adicionado à superfície de slots (chamado por `AnnotationOptionsToolBarContents.qml`).

### Modelos e menus ligados às plataformas

- `core_factory.cpp`: registry de modelos (`QPointer<QObject>`) com `spectacle_qt_register_capture_mode_model`/`..._recording_mode_model` e broadcasts `spectacle_qt_broadcast_capture_modes`/`..._recording_modes`; `CaptureModeModel`/`RecordingModeModel` se registram no `Initialize` (via `Upcast<QAbstractListModel>`).
- `ImagePlatform.setFakeModes(grab, shutter)` e `VideoPlatform.setFakeModes(recording, formats)` atualizam espelhos atômicos (`current_grab_modes()`/`current_shutter_modes()`/`current_recording_modes()`) e disparam os broadcasts; os modelos, seus defaults e os menus (`ScreenshotModeMenu`, `RecordingModeMenu`, `OptionsMenu` → `Capture On Click`) passam a ler o estado atual das plataformas em vez de constantes default.
- `ModelsHarness.qml` ganhou 4 checagens (`capture_model_follows_platform_grab_modes`, `capture_model_restored_with_platform`, `recording_model_follows_platform_modes`, `recording_model_restored_with_platform`).

### Evidências F3.5

- `fixtures/spikes/spectacle-qt-overlay.log`: **49 PASS, 0 FAIL** (14 novas checagens multi-tela: instâncias, `captureWindows`, `allExposed`→`reset`, DPR máximo, união de telas, títulos `Unsaved*`/anterior, sincronização de visibilidade, `setVisibilityForAll`, remoção no destrutor e `screenRemoved`), sem `TypeError`/`ReferenceError`.
- `fixtures/spikes/spectacle-qt-pages.log`: **63 PASS, 0 FAIL** (tamanho fixo/paleta/reatividade do diálogo; tamanho mínimo/paleta/mudança de paleta/salvamento e restauração `[ViewerWindow]` do viewer).
- `fixtures/spikes/spectacle-qt-models.log`: **39 PASS, 0 FAIL**.
- `fixtures/spikes/spectacle-qt-selection.log` (32/0), `spectacle-qt-geometry.log` (33/0), `spectacle-qt-settings.log` (golden F1) reexecutados; workspace **110 testes**; fmt/clippy limpos.

## Evidências de execução (offscreen)

### 1. Harness QML `SettingsHarness` — `fixtures/spikes/spectacle-qt-settings.log`

Comando:
```bash
SPECTACLE_CONFIG=.tmp/spectacle-qt/settings-input.spectaclerc \
LANG=pt_BR.UTF-8 LC_ALL=pt_BR.UTF-8 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
cargo run -q -p spectacle-qt --example qt_bridge_probe -- SettingsHarness
```

```text
qml: SETTINGS_TEST_INITIAL autoSave=false template=Old_<yyyy> preview=Old_2026 includePointer=false
qml: SETTINGS_TEST_ENUMS magnifier=2 never=0 always=1 shiftHeld=2 remember=2 neverR=0 alwaysR=1 untilClosedR=2
qml: SETTINGS_TEST_CHANGED autoSave=true includePointer=true release=true magnifier=1 remember=1 delay=1.5 mode=4 onClick=true sysAudio=true rect=10,20,300,200 template=Foto_<dddd>_<dd>_<MMMM>_<yyyy>_<HH><mm><ss>_<title>
qml: SETTINGS_TEST_GOLDEN preview=Foto_sexta-feira_22_março_2019_204325_Spectacle
qml: SETTINGS_TEST_SAVED ok=true
```

O `spectaclerc` gravado contém os valores alterados (`autoSaveImage=true`, `includePointer=true`, `useReleaseToCapture=true`, `showMagnifier=ShowMagnifierAlways`, `rememberSelectionRect=Always`, `captureDelay=1.5`, `captureMode=ActiveWindow`, `captureOnClick=true`, `selectionRect=10,20,300,200`, `imageFilenameTemplate=Foto_<dddd>_..._<title>`) e preserva os demais grupos/chaves. O golden `Foto_sexta-feira_22_março_2019_204325_Spectacle` é idêntico ao da F1.

### 2. Harness QML `SelectionHarness` — `fixtures/spikes/spectacle-qt-selection.log`

Comando (config vazia ⇒ padrões do kcfg):
```bash
: > .tmp/spectacle-qt/selection-spectaclerc
SPECTACLE_CONFIG=.tmp/spectacle-qt/selection-spectaclerc \
LANG=pt_BR.UTF-8 LC_ALL=pt_BR.UTF-8 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
cargo run -q -p spectacle-qt --example qt_bridge_probe -- SelectionHarness
```

Resultado: **32 verificações PASS, 0 FAIL** (`SELECTION_TEST_RESULT pass=32 fail=0`), cobrindo:
- enums `SelectionEditor.*` (0..10) e `SelectionEditor.FollowMouse === 1`;
- `configureScreens` + `screensRect`/`devicePixelRatio`;
- arrastar fora (100,100)→(300,250) = retângulo 201×151 (devicePixel=1), propriedades de `Selection` (`x/y/width/height/left/top/right/bottom/horizontalCenter/verticalCenter/size/rect/empty`), sinal `rectChanged` recebido por `Connections`, `handlesRect` = (91,91) 219×169;
- release sem aceitar; duplo clique aceita (rect 100,100,201,151, actions=0);
- `Settings.useReleaseToCapture = true` (setter customizado → store) + arrastar/soltar aceita (rect 10,10,51,61);
- setas: Left (15 px), Shift+Left (1 px físico + lupa visível), soltar Shift oculta lupa, Alt+Right (redimensiona para 215 + lupa BottomRight), Up (y=85);
- botão direito limpa a seleção e inicia arraste fora; Return com seleção vazia aceita `screensRect` (0,0,1000,800);
- `acceptSelection(3)` retorna true, emite `accepted` com actions=3;
- cursor de hover: 17 (OpenHand) dentro, 2 (Cross) fora;
- memória `Always`: aceitar (10.4,20.6,30.2,40.1) persiste (10,20,31,41) e `reset()` restaura; `UntilClosed` mantém a seleção no reset.

### 3. Testes e lint do workspace

```text
cargo test --workspace  → 110 testes passando (F3.5)
  spectacle-domain 40 · spectacle-config 28 · spectacle-capture 19
  spectacle-capture-kwin 4 · spectacle-capture-xcb 7 · spectacle-qt 12
cargo clippy --workspace --all-targets -- -D warnings → limpo
cargo fmt --all -- --check → limpo
```

## Divergências e limitações conhecidas (F3 em andamento)

1. **(Resolvido na F3.2/F3.3)** O `CaptureOverlay.qml` completo foi portado e carrega offscreen com `Geometry`, `SpectacleCore`, `CaptureWindow`/`contextWindow`, `ImagePlatform`/`VideoPlatform`, `AnnotationDocument` real e os três modelos; ver as seções F3.2/F3.3 acima.
2. **(Resolvido na F3.2)** O `eventFilter` C++ sobre o `QQuickItem` raiz existe no `CaptureWindow` (faz `dprRound(scenePosition)`, `mapSceneToLogicalGlobalPoint` com `window()->position()` e `item->setCursor`) e é exercitado pelo selftest do overlay.
3. **`reset()`**: recebe `screensRect`/`dpr` via `configureScreens` a partir da tela primária; a agregação multi-janela (`CaptureWindow::instances()`, `maxDevicePixelRatio`, `allExposed`) ainda não foi ligada (ver item 12).
4. **`Selection`:** propriedades `x/y/width/height/left/top/right/bottom/horizontalCenter/verticalCenter/rect` são somente leitura no QML (o C++ tem `WRITE`); o QML do Spectacle só lê essas propriedades. Escritas via API C++/Rust (`setSelectionRect` etc.) existem no engine.
5. **Enum `Location`:** no QML o valor 1 chama-se `FollowMouse` (alias de `Outside` no C++); o nome `Outside` não é exposto no QML (não é usado por nenhum `.qml` do Spectacle).
6. **`Settings.selectionRect`:** o campo em cache do singleton não é atualizado quando o `SelectionEditor` persiste a região lembrada (o `SettingsStore` é atualizado e `reset()` lê do store); sincronização com o objeto QML `Settings`/SettingsDialog fica para o portão da F3/F7.
7. **`Settings` parcial:** cobre as chaves usadas pelo overlay/seleção + spike; faltam `ocrLanguages`, `closeAfterOcr`, `clipboardGroup`, `launchAction`, `printKeyRunningAction`, `imageCompressionQuality`, `preferredImageFormat`, `imageSaveLocation`, `videoSaveLocation`, templates/locais de vídeo, etc. (F4/F7).
8. **`filenamePreview`:** usa timestamp UTC atual e basename sem extensão (o C++ anexa a extensão do formato preferido); `previewForAt` permite comparar com o golden da F1.
9. **CI:** a job `rust` agora instala `qt6-base-dev`, `qt6-declarative-dev` e `libgl1-mesa-dev` no Ubuntu 24.04 para compilar `spectacle-qt`; os harnesses QML são executados localmente/offscreen (evidências acima), não no CI.

10. **F3.2 — `I18nContext` mínimo:** os textos do overlay são o texto fonte em inglês (sem KF6/ki18n); traduções entram na F7 (i18n).
11. **F3.2 — menus são stubs QML:** `ExportMenu`, `OptionsMenu`, `HelpMenu`, `ScreenshotModeMenu`, `RecordingModeMenu`, `TextContextMenu` só expõem `visible=false` e `popup()`; os menus reais (MenuHost/C++ ou modelos Rust) ficam para a F3/F7.
12. **F3.2 — `CaptureWindow` mínimo:** não aplica ainda `MaximizeUsingFullscreenGeometryHint`, `xdg_toplevel` = `region-editor`, múltiplas janelas sincronizadas, `allExposed`, `screenRemoved`, atalhos `QShortcut` Save/SaveAs/Copy/Print, `setScreen`/`syncGeometryWithScreen` completos nem `WindowTransparentForInput` da gravação; `captureWindows` contém só a própria janela.
13. **F3.2 — `SpectacleCore` mínimo:** só as propriedades lidas pelo overlay; sem captura, exportação, OCR, gravação, retângulo de seleção persistente atualizado no QML `Settings.selectionRect`, etc.
14. **(Resolvido na F3.3)** `VideoPlatform.RecordingMode`/`Format` agora usam os bit flags reais do C++ (1/2/4 e 1/2/4/8), com variantes reservadas para fechar as potências dos enums sequenciais do CXX-Qt.
15. **F3.2 — `Geometry` parcial:** `logicalScreensRect`/`platformUnifiedRect` (dependem de `QGuiApplication::screens()`) e `isEmpty`/`isNull`/`rectContains(rect, valor, orientations)` ainda não expostos; o overlay atual usa apenas as funções já portadas.

16. **(Resolvido na F3.5)** `CaptureModeModel`/`RecordingModeModel` acompanham `ImagePlatform.supportedGrabModes`/`VideoPlatform.supportedRecordingModes` via registry/broadcast em `core_factory.cpp` (e menus usam o estado atual); atalhos globais dos modelos (`shortcuts`) continuam vazios até `KGlobalAccel`/`ShortcutActions` (F7).
17. **F3.3 — `InlineMessageModel` simplificado:** usa reset do modelo (sem `beginInsertRows`/`dataChanged` finos), `copyToClipboard`/`openContainingFolder` são no-op e `push()` exposto ao QML é `pushMessage(...)` com argumentos escalares (o C++ usa um `Item` estruturado); timers de delay/timeout vivem no delegate QML como no original.
18. **F3.3/F3.5 — páginas sem lógica de aplicação:** `SpectacleCore.takeNewScreenshot/cancelScreenshot/startRecording/finishRecording/startOcrExtraction` são no-op (backend fake); `CaptureWindow` em modo Dialog/Viewer já aplica paleta, tamanho fixo reativo, mínimo reativo, atalhos `QShortcut` e `[ViewerWindow]`; `RecordingView` só é instanciado com `videoMode=true` (não exercitado; depende de `QtMultimedia`); o drag-and-drop real do `ViewerWindow::startDrag()` (exportar temp/URL) entra na F4 (hoje `startDrag` apenas move a janela, como `startSystemMove`).
19. **F3.3 — `CaptureOptions`/`RecordOptions`/`ShortcutsTextBox`/`NewScreenshotToolButton` ainda não portados** (usados pelos menus de opções e pela dica de atalhos do overlay; entram com os menus reais).

20. **(Resolvido na F3.4/F3.5)** Menus são `QMenu` reais via `menu_shim.cpp` + `src/menus.rs` (Options/Screenshot/Recording/Export/Help/TextContext), com ações de opções ligadas a `Settings` e menus de modo lendo os modos atuais das plataformas; exportar/ajuda/preferências/delay ainda apenas logam até F4/F7. `HelpMenu`/`ExportMenu` têm apenas o subconjunto modelado no shim (Purpose/KService/OCR/impressão reais entram na F4/F7).
21. **(Resolvido na F3.5, exceto exclusão por imagem)** `CaptureWindow` multi-tela: engine QML compartilhado, `instances()`, `allExposed`→`configureScreens`+`reset`, DPR máximo, sync de visibilidade/títulos, `xdg_toplevel` via `KWaylandExtras` (condicional), `screenRemoved`, tamanho fixo reativo do Dialog, mínimo reativo do Viewer e `[ViewerWindow]` compatível com `KWindowConfig`. Falta apenas não criar `CaptureWindow` para telas fora do recorte da imagem quando a captura real (F4) definir a imagem; o estado `Window-Maximized` do `[ViewerWindow]` não é restaurado (só Width/Height, como `restoreWindowSize`).
22. **F3.4/F3.5 — i18n condicional:** fora do ambiente com KF6I18nQml o fallback devolve textos-fonte em inglês; o domínio `spectacle` é registrado uma vez em `sharedQmlEngine()` (o `main` real da F8 deve mantê-lo antes de criar janelas, como `Main.cpp`).

## Próximos passos da F3

1. Concluir os itens restantes da F3: snapshots visuais do overlay 1×/1,5×/2× comparados ao C++ (exige oráculo C++ 6.8.80), atalhos Esc/Close/Quit/Ctrl+N/Help da janela e o restante de UI/acessibilidade/RTL das barras.
2. Fiar o anel completo de aplicação (F4): exportação, diálogos de salvar/color/fonte/impressão e `SpectacleCore` real; depois gravação (F5), OCR/anotação (F6), integrações/i18n/acessibilidade (F7), paridade/cutover (F8).
3. Manter evidências de probe em `fixtures/spikes/` e `[x]` na `MATRIZ-PARIDADE.md` só com teste + evidência.
