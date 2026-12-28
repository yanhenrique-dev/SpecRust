# Fronteira C++ / Rust

A lógica do Spectacle (domínio, CLI, D-Bus, configuração, captura KWin/XCB,
exportação, anotação, OCR, gravação, modelos QML, actor da aplicação) roda em
Rust. O C++ ficou restrito à **cola com APIs do Qt/KDE que o `cxx-qt` 0.10
ainda não expõe** e aos **harnesses de teste** (QtTest/QML) que exercitam essa
cola. Todo o C++ vive em `crates/spectacle-qt/cpp/`.

## Mapa dos arquivos

### Cola (shims)

| Arquivo | Linhas | O que faz | Por que ainda é C++ |
|---|---:|---|---|
| `core_factory.cpp/.h` | 1265+205 | Cria/registra `SpectacleCore`, `VideoPlatform`/`ImagePlatform` (QML singletons), `InlineMessageModel`, logging (`SPECTACLE_LOG`) e fiações de `QMetaObject`/`QTimer`. | Requer `QML_ELEMENT`/`QQmlEngine`/`QMetaObject` e macros de registro de tipos QML. |
| `capture_window.cpp/.h` | 1727+295 | `CaptureWindow`: `QQuickView`/QWindow para overlay, diálogo e viewer; eventos de teclado/mouse; posicionamento multi-tela; `xdg_toplevel`. | `QQuickView`, `QWindow`, `QEvent`/`QKeyEvent` e `QQmlComponent` não são ligados pelo cxx-qt-lib. |
| `export_shim.cpp/.h` | 1476+148 | Save/SaveAs/CopyImage/CopyPath, KIO remoto, KSystemClipboard, QPrinter/QPrintDialog, KNotification, Purpose, DnD, QR (Prison), abrir em apps (KService/KOpenWithDialog). | `QClipboard`, `QPrinter`, `QFileDialog`, KIO/KNotification/Purpose/Prison/KService não têm binding em `cxx-qt-lib`. |
| `recording_shim.cpp/.h` | 771+64 | `KPipeWireRecord` (VP9/WebM, áudio do sistema/microfone), stream screencast e estado do recorder. | API C++ do KPipeWire (`setRecordSystemAudio`, `setOutput`, `start/stop`). |
| `ocr_shim.cpp/.h` | 800+56 | Worker Tesseract em thread persistente, timeout, catálogo de idiomas, notificação `ocrTextExtracted`, arquivo temporário e ação "Open in Text Editor" (KIO). | `tesseract::TessBaseAPI` e `KNotificationAction`. |
| `annotation_shim.cpp/.h` | 640+65 | Ponte para KQuickImageEditor (`AnnotationDocument`, `AnnotationTool`, render/crop/sync) e diálogos de fonte/cor. | Classes C++ do KQuickImageEditor (`kquickimageeditor/annotationdocument.h`). |
| `main_runtime.cpp` | 441 | Bootstrap do binário `spectacle`: `QApplication`, loop de eventos, janela de região/diálogo, `spectacle_qt_main_*`, `spectacle_qt_main_shutdown` (fecha CaptureWindows e encerra o worker OCR). | Ponto de entrada que precisa instanciar `QGuiApplication`/`QQuickView`. |
| `qt_ffi.cpp/.h` | 65+26 | Thunks mecânicos de binding (estilo cxx-qt-lib): `QLocale` por valor (`system`/`from_name`/`toString`/nomes), enumeração de `QScreen`, `platformName`, `devicePixelRatio` e `setDesktopFileName`. | cxx não mapeia retorno por valor de tipos opacos nem `QList<QScreen*>`; toda a lógica (parse das telas, união dos retângulos, JSON de gravação, formatação/idiomas, caminho de configuração) está em `src/qt_ffi.rs` e `src/screens.rs`. |
| `menu_shim.cpp/.h` | 392+50 | `QMenu`/`QWidgetAction`/`QDoubleSpinBox` para menus ancorados em itens QML, propriedades Wayland de popup e menu de contexto de texto. | `QMenu`/`QWidgetAction` (Qt Widgets) não existem no cxx-qt-lib. |
| `selection_factory.cpp/.h` | 13+8 | Cria/destrói o QObject `Selection` (definido em Rust via cxx-qt) a partir do `SelectionEditor`. | cxx-qt 0.10 não oferece construtor Rust de QObject; o C++ instancia a classe gerada. |
| `spectacle_debug.cpp/.h` | 3+7 | `Q_LOGGING_CATEGORY(SPECTACLE_LOG, "spectacle")`. | `QLoggingCategory` não é ligado pelo cxx-qt-lib 0.10. |

### Harnesses de teste (`*_selftest.cpp`)

| Arquivo | Linhas | Cobertura |
|---|---:|---|
| `overlay_selftest.cpp` | 1296 | Overlay de região (máscaras, alças, lupa, labels, barras, DPR, RTL). |
| `settings_selftest.cpp` | 711 | Diálogo de Preferências (4 páginas, aplicar/cancelar/defaults). |
| `export_selftest.cpp` | 2510 | ExportManager (encode, diálogo, clipboard, impressão, KIO, DnD, QR, Purpose). |
| `pages_selftest.cpp` | 2866 | `DialogPage`/`ViewerPage` (abas, ações, zoom, menus, títulos, inline messages). |
| `annotation_selftest.cpp` | 2516 | Anotação KQuickImageEditor (ferramentas, crop, undo/redo, sessão persistida). |
| `ocr_selftest.cpp` | 1514 | OCR (Tesseract real/fake, idiomas, preferências, notificação, KIO). |
| `i18n_selftest.cpp` | 613 | KI18n, 58 catálogos, RTL, troca de idioma. |
| `sys_selftest.cpp` | 135 | Sessão, activation token, categoria de log, ícone. |

Os probes Rust em `crates/spectacle-qt/examples/` apenas inicializam o
`QApplication`/QML e chamam os selftests via `spectacle-qt`; a saída é o
número de falhas (exit code). Todos rodam offscreen em `scripts/test_all.sh`
(grupo `qt`).

## O que foi migrado nesta rodada

- Todo o C++ foi movido de `crates/spectacle-qt/*.cpp|h` para
  `crates/spectacle-qt/cpp/`, deixando explícita a fronteira; o `build.rs` e as
  bridges `include!("spectacle-qt/cpp/...")` foram atualizados.
- **`qlocale_shim` e `screens_shim` removidos:** a formatação localizada de
  datas (`format_date_token`), os nomes de idioma (`locale_native_language_name`
  / `locale_language_name`), o parse das telas, a união `logicalScreensRect`/
  `platformUnifiedRect`, o `recording_screens_json` e o `config_path` passaram
  para Rust (`src/qt_ffi.rs`, `src/screens.rs`, `src/config.rs`), com testes
  unitários novos (`qr_message_text`, `screens::united`, `format_dpr`).
- **`qr_message_text` (QR/HTML) migrado de `export_shim.cpp` para Rust**
  (`export_manager.rs`): escape HTML + linkificação de URLs http/https/ftp/file
  com `regex`, coberto por teste unitário e pelo `export_probe`.
- **`spectacle_qt_main_set_desktop_file` e `spectacle_qt_main_capture`
  migrados de `main_runtime.cpp` para `main_runtime.rs`** (o segundo agora usa
  `eprintln!` com o mesmo formato de log).
- `ocr_shim.cpp`: corrigida a ordem de destruição no encerramento do processo.
  O `Tesseract` mantém singletons globais (`Dict::GlobalDawgCache()` → caches
  de dawgs e `GlobalParams()`); antes, o worker OCR podia estar carregando
  modelos (`Init`) quando o processo chamava `exit()`, e os destrutores
  estáticos rodavam em paralelo ao worker (double-free/corrupção de heap,
  reproduzido em ~4–96% das execuções com `eng.traineddata`). Agora
  `ensureWorker()` cria esses singletons na thread principal (`ClearPersistentCache()`
  + uma instância temporária que dispara `GlobalParams`) e registra um
  `atexit` que faz `join` no worker **antes** dos destrutores estáticos;
  `spectacle_qt_main_shutdown()` também chama `spectacle_qt_ocr_shutdown()`.
  Validado com 40/40 execuções consecutivas de `ModelsHarness` e no grupo `qt`
  completo.
- `scripts/` reorganizado em `scripts/qa/` (probes de comportamento) e
  `scripts/release/` (empacotamento/release), com `scripts/test_all.sh` como
  runner único de toda a suíte.

### Estado após a rodada de `qt_ffi`

- C++ restante: 20,7 mil linhas, das quais ~12,0 mil são harnesses de teste
  (`*_selftest.cpp`); os shims de produção somam ~8,7 mil linhas.
- Já em Rust: `qlocale`, `screens` (lista parse/união/JSON), `config_path`,
  `qr_message_text`, `set_desktop_file`, log de `capture`, além de toda a
  lógica de domínio/config/captura/exportação/OCR/anotação/gravação.

## Limites da migração restante

Remover os shims exigiria bindings que o `cxx-qt` 0.10 não oferece:
`QQuickView`/`QWindow`/eventos, Qt Widgets (`QMenu`, `QWidgetAction`),
`QClipboard`/`QFileDialog`/`QPrinter`, `QLocale`, `QScreen`/`QGuiApplication::screens()`,
`QLoggingCategory`, além das bibliotecas C++ KDE (KIO, KNotification, KPipeWire,
KQuickImageEditor, Purpose, Prison). Migrar os shims para Rust significaria
reimplementar essa camada de bindings (ou trocar de toolkit), o que está fora
do escopo de uma migração de lógica: o Rust já é dono de todo o comportamento e
o C++ é apenas adaptação de API, coberta por testes offscreen e de integração.
