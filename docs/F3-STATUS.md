# F3 — Status (início): casca QML/CXX-Qt, `Settings` e `SelectionEditor`/`Selection`

- **Data:** 2026-12-25
- **Escopo iniciado:** promoção do spike `cxx-qt-settings` para o crate `crates/spectacle-qt` (módulo QML `org.kde.spectacle.private`), com `Settings`, `Geometry`, `SpectacleCore`/`VideoPlatform`, `SelectionEditor` e `Selection`, sobre um motor puro de seleção em `spectacle-domain::selection`.
- **Situação (F3.2):** `CaptureOverlay.qml` real + 28 QMLs auxiliares portados e carregando offscreen via `CaptureWindow` mínimo (QQuickView + contexto + prelude `AnnotationDocument` + eventFilter C++ → `SelectionEditor`), com selftest de overlay **35/0** e `Geometry` **23/0**. Ainda faltam `DialogPage`/`ViewerPage`, modelos, menus reais, i18n KF6 e snapshots visuais comparados ao C++.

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
cargo test --workspace  → 101 testes passando (inalterado; selftests QML são exemplos)
cargo clippy --workspace --all-targets -- -D warnings → limpo
cargo fmt --all -- --check → limpo
Harnesses offscreen: Settings (golden F1) · Selection 32/0 · Geometry 23/0 · Overlay 35/0
```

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
cargo test --workspace  → 101 testes passando
  spectacle-domain 40 · spectacle-config 27 · spectacle-capture 19
  spectacle-capture-kwin 4 · spectacle-capture-xcb 7 · spectacle-qt 4
cargo clippy --workspace --all-targets -- -D warnings → limpo
cargo fmt --all -- --check → limpo
```

## Divergências e limitações conhecidas (F3 em andamento)

1. **`CaptureOverlay.qml` completo ainda não portado.** Para carregar o QML real faltam: `Geometry` (singleton QML com `rectIntersects`, `rectContains`, `rectBounded`, `rawSize`, `mapFromPlatformRect` etc.), `SpectacleCore`, `CaptureWindow`/propriedade de contexto `contextWindow`, `ImagePlatform`/`VideoPlatform`, `AnnotationDocument`/`AnnotationBridge` (KQuickImageEditor), `InlineMessageModel`, `CaptureModeModel`/`RecordingModeModel` e os arquivos QML auxiliares (`Handle.qml`, `Magnifier.qml`, `DashedOutline.qml`, `SizeLabel.qml`, barras).
2. **Entrada de eventos:** o `eventFilter` C++ sobre o `QQuickItem` raiz (que faz `dprRound(scenePosition)`, `mapSceneToLogicalGlobalPoint` com `window()->position()` e `item->setCursor`) ainda não existe; por ora os invokables recebem coordenadas lógicas globais e o cursor é exposto por `cursorShape()`.
3. **`reset()`**: recebe `screensRect`/`dpr` via `configureScreens` (a agregação `CaptureWindow::instances()`, `maxDevicePixelRatio` e `Geometry::mapFromPlatformRect(window->geometry(), dpr)` será ligada quando a `CaptureWindow` existir).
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
14. **F3.2 — `VideoPlatform.RecordingMode`:** o qenum do CXX-Qt gera índices 0..3 (o C++ usa bit flags 0,1,2,4); só `NoRecordingModes` (=0) é usado pelo QML carregado hoje; corrigir ao portar `RecordingSettingsColumn`/gravação (F5).
15. **F3.2 — `Geometry` parcial:** `logicalScreensRect`/`platformUnifiedRect` (dependem de `QGuiApplication::screens()`) e `isEmpty`/`isNull`/`rectContains(rect, valor, orientations)` ainda não expostos; o overlay atual usa apenas as funções já portadas.

## Próximos passos da F3

1. Portar `DialogPage`/`ViewerPage`/`CaptureSettingsColumn`/`RecordingSettingsColumn`/`CaptureModeButtonsColumn`/`RecordingModeButtonsColumn` + modelos (`CaptureModeModel`, `RecordingModeModel`, `InlineMessageModel`) e `ImagePlatform` fake, tornando o fluxo diálogo → overlay → viewer navegável com backend fake.
2. Portar os menus reais (`ExportMenu`, `OptionsMenu`, `HelpMenu`, `ScreenshotModeMenu`, `RecordingModeMenu`, `TextContextMenu`) e `I18nContext` via KF6/ki18n.
3. Completar `CaptureWindow` (flags fullscreen/multi-tela, sincronização de visibilidade, atalhos, `allExposed`/`reset`, `xdg_toplevel`) e `Geometry` (`logicalScreensRect`/`platformUnifiedRect`/`isEmpty`/`isNull`).
4. Testes de UI (clique por botão, foco/tab order, RTL, tema) e snapshots visuais do overlay 1×/1,5×/2× comparados ao C++; fechar `UID` e `OVL` restantes.
