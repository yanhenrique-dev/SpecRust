# F3 — Status (início): casca QML/CXX-Qt, `Settings` e `SelectionEditor`/`Selection`

- **Data:** 2026-12-25
- **Escopo iniciado:** promoção do spike `cxx-qt-settings` para o crate `crates/spectacle-qt` (módulo QML `org.kde.spectacle.private`), com `Settings`, `SelectionEditor` e `Selection`, sobre um motor puro de seleção em `spectacle-domain::selection`.
- **Situação:** ponte QML oficial compilando e validada offscreen; lógica de `Selection.cpp`/`SelectionEditor.cpp` portada e testada; `CaptureOverlay.qml` completo ainda não carregado (depende de `Geometry`, `SpectacleCore`, `CaptureWindow`, `AnnotationDocument`, modelos e imagens de plataforma).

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

## Próximos passos da F3

1. Expor `Geometry` como singleton QML (funções usadas por `CaptureOverlay.qml` + arredondamentos por DPR).
2. Portar `CaptureOverlay.qml` + `Handle.qml`/`Magnifier.qml`/`DashedOutline.qml`/`SizeLabel.qml` para o módulo `org.kde.spectacle.private`, com `CaptureWindow` mínimo (`QQuickView`/`contextWindow`) e `eventFilter` C++ chamando os invokables de `SelectionEditor`.
3. Portar `SpectacleCore` mínimo + `ImagePlatform`/`VideoPlatform` fake, `CaptureModeModel`/`RecordingModeModel` e `InlineMessageModel` para tornar `DialogPage`/`ViewerPage` navegáveis com backend fake.
4. Testes de UI (clique por botão, foco/tab order, RTL, tema) e snapshots visuais 1×/1,5×/2×; fechar os itens `UID` e `OVL` da matriz.
