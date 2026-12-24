# Plano de Migração do Spectacle para Rust

> **Entendimento da ferramenta + arquitetura + workflow completo de migração**
> **Data:** 2026-12-23
> **Fonte analisada:** snapshot `spectacle-master` (KDE/spectacle, `PROJECT_VERSION 6.8.80`, baixado de github.com/KDE/spectacle), extraído em `../spectacle-master/`
> **Dependência de anotação analisada:** KQuickImageEditor `0.7.0.1` (tag `v0.7.0.1`, 11.261 linhas entre C++/H/QML/GLSL)
> **Documento complementar:** [`MATRIZ-PARIDADE.md`](MATRIZ-PARIDADE.md) — checklist vivo com todos os itens que precisam ficar verdes
> **Status:** plano proposto (pré-aprovação); nenhum código do aplicativo foi alterado nesta etapa.

---

## 0. Resumo executivo

O **Spectacle** é o utilitário de captura de tela do KDE Plasma. No snapshot analisado ele faz quatro coisas principais, todas com interface gráfica em Qt Quick/QML + Kirigami:

1. **Captura imagens** (tela toda, monitor atual, janela ativa, janela sob o cursor, região retangular recortável, tela toda escalada por CLI), com atraso, captura por clique, ponteiro, decoração e sombra opcionais.
2. **Anota imagens** num editor embutido (recorte, seleção, desenho livre, marca-texto, linha, seta, retângulo, elipse, pixelado, desfoque, texto e numeração, com opções por ferramenta, undo/redo, zoom, pan e edição de texto).
3. **Exporta** a imagem (salvar, salvar como, copiar imagem, copiar caminho, arrastar e soltar, imprimir, abrir em outros apps, compartilhar via KDE Purpose, salvar em local remoto via KIO), com nomes automáticos por template, numeração sequencial, QR code automático e OCR via Tesseract.
4. **Grava a tela** em Wayland/KWin (região, janela ou tela) via KWin Screencasting + PipeWire, com formatos WebM/VP9, MP4/H.264, WebP animado e GIF, áudio de sistema e microfone opcionais, ícone animado na bandeja, notificações e player embutido.

### Números do que existe hoje

| Item | Quantidade | Onde |
|---|---:|---|
| Arquivos totais no snapshot | 291 | `spectacle-master/` |
| C++/headers próprios | 87 arquivos · 14.516 linhas | `src/` |
| QML próprio | 46 arquivos · 4.319 linhas | `src/Gui/` |
| Formulários Qt Widgets (`.ui`) | 3 | `src/Gui/SettingsDialog/` |
| Traduções | 58 arquivos `.po` | `po/` |
| Testes automatizados existentes | 1 arquivo · 6 funções de teste | `tests/FilenameTest.cpp` |
| Opções de linha de comando (snapshot) | 23 | `src/CommandLineOptions.h` |
| Ações de desktop | 9 | `desktop/org.kde.spectacle.desktop.cmake` |
| Ações globais (atalhos) | 10 | `src/ShortcutActions.cpp` |
| Métodos D-Bus + sinais | 10 métodos no XML + 4 sinais | `dbus/org.kde.Spectacle.xml` |
| Páginas de Preferências | 4 | `SettingsDialog.cpp` |
| Ferramentas de anotação | 13 botões (None, Crop, Select + 10 de criação) | `AnnotationsToolBarContents.qml` + KQuickImageEditor |
| Blocos de configuração no `spectaclerc` | 4 grupos do kcfg + `[Annotations]` (KQuickImageEditor) + `[ViewerWindow]` | `spectacle.kcfg`, `annotationconfig.kcfg`; verificado no arquivo real 6.8.4 |
| Placeholders de nome de arquivo | 34 | `ExportManager.cpp` |

### Recomendação em uma frase

**Migrar toda a lógica do Spectacle para Rust, mantendo a interface QML/Kirigami existente como casca declarativa via CXX-Qt (Trilha A).** Isso troca as ~14,5 mil linhas de C++ próprio por Rust, preserva pixel a pixel os 46 arquivos QML e as integrações KDE, e permite entregar valor em fases curtas. Se o requisito for um binário **100% Rust sem Qt/KF6/KQuickImageEditor**, o plano inclui a **Trilha B** (Fases 9–12), que só deve começar depois da paridade da Trilha A.

> **Transparência sobre “migração para Rust”:** na Trilha A, Rust passa a ser dono de todo o domínio, estado, captura, gravação, exportação, OCR, configuração, CLI, D-Bus e orquestração. Permanecem em C++/Qt apenas: (a) a camada de apresentação QML/Kirigami e os 3 formulários `.ui`; (b) adaptadores finos (`qt-shim/`) para tipos que não têm equivalente Rust maduro (KQuickImageEditor, KIO, KGlobalAccel, KNotification, QPrinter, diálogos Qt); (c) as bibliotecas Qt 6 / KDE Frameworks 6. A Trilha B remove essas três dependências e reescreve a apresentação e a anotação em Rust nativo.

### Cronograma macro (Trilha A)

Premissa de equipe: **2 devs Rust + 1 dev Qt/QML/KDE + QA compartilhado**. Estimativa: **18–24 semanas** até o cutover estável, com paralelismo a partir da Fase 1. A Trilha B adiciona **12–18 semanas** e exige um spike de framework antes de qualquer compromisso.

| Fase | Nome | Duração estimada | Portão principal |
|---|---|---:|---|
| F0 | Preparação, baseline e andaime | 1–2 sem | Baseline executável + 4 spikes aprovados |
| F1 | Domínio, contratos e configuração | 2 sem | Config compatível + filename 100% |
| F2 | Captura de imagem (KWin + X11) | 2–3 sem | 6 modos de captura + DPR multi-monitor |
| F3 | Casca QML/CXX-Qt + overlay | 2–3 sem | Telas renderizam e operam via Rust |
| F4 | Exportação, clipboard, DnD, QR, print | 3 sem | Matriz de exportação verde |
| F5 | Gravação de tela | 3–4 sem | 4 formatos + áudio + bandeja |
| F6 | OCR + integração da anotação | 2 sem | OCR e 13 ferramentas operacionais |
| F7 | Integrações KDE + Preferências + i18n | 2–3 sem | CLI/D-Bus/atalhos/config 100% |
| F8 | Paridade total, beta, cutover | 3 sem | Matriz 100% + release + rollback |

---

## 1. Entendimento da ferramenta

### 1.1 O que é e como é construída

O Spectacle é um aplicativo **C++23 + Qt 6.11+ + KDE Frameworks 6.30+**, com interface em **Qt Quick/QML**. O snapshot exige ainda:

- `KQuickImageEditor 0.7` (`AnnotationDocument`, `AnnotationViewport`, `AnnotationTool`, `CropTool`, `TextTool`, etc.) para anotação;
- `KPipeWire` para gravação e codificação via PipeWire;
- `PlasmaWaylandProtocols` + `LayerShellQt` para a interface sobreposta em Wayland;
- `Tesseract` (obrigatório no build atual) para OCR;
- `KF6Purpose` (opcional) para compartilhamento;
- `KF6DocTools` (opcional) para documentação;
- `XCB` (X11) opcional via `-DWITH_X11=ON`;
- `Qt6::PrintSupport`, `Qt6::Multimedia`, `Qt6::DBus`, `Qt6::Widgets` etc.

No ambiente local analisado (CachyOS, KDE Wayland): **Rust 1.100.1**, **Qt 6.12.1**, **KF6 6.33**, **KWin 6.8.4**, **Spectacle instalado 6.8.4**, **KQuickImageEditor 0.7.0.1**, **Tesseract 5.5.5** (apenas `eng` e `osd` instalados em `/usr/share/tessdata`).

> **Achado importante de compatibilidade:** o snapshot 6.8.80 usa a interface D-Bus `org.kde.KWin.ScreenShot3`, mas o KWin 6.8.4 instalado nesta máquina expõe apenas `/org/kde/KWin/ScreenShot2`. O Spectacle 6.8.4 instalado também tem uma opção `-t/--transientonly` que já não existe no snapshot 6.8.80. O plano trata isso explicitamente: o backend Rust deve negociar **ScreenShot3 com fallback para ScreenShot2**, e a CLI deve documentar a compatibilidade com `-t`.

### 1.2 Mapa do código-fonte

| Caminho | Papel | Tamanho |
|---|---|---:|
| `src/Main.cpp` | `QApplication`, `KAboutData`, parsing inicial, `KDBusService::Unique`, serviço `org.kde.Spectacle`, ligação de sinais D-Bus, início do `SpectacleCore` | 6,3 KB |
| `src/SpectacleCore.h/.cpp` | **Coração da aplicação**: singleton, modos de início, animação de atraso, janelas de captura/viewer, integração com plataformas, export manager, OCR, gravação, notificações, atalhos globais, tema/título/visibilidade das janelas | 76,5 KB |
| `src/CommandLineOptions.h/.cpp` | Definição das 23 opções CLI | 5,5 KB |
| `src/CaptureModeModel.*`, `RecordingModeModel.*`, `VideoFormatModel.*` | Modelos QML de modos suportados, rótulos e atalhos | ~17 KB |
| `src/ExportManager.h/.cpp` | Exportação de imagem/vídeo, templates de nome, salvamento local/remoto (KIO), clipboard, arquivo temporário, QR, impressão | 49 KB |
| `src/Geometry.*` | Conversões lógicas ↔ nativas, DPR, retângulos, arredondamento por pixel físico | 18 KB |
| `src/ImageMetaData.h` | Metadados embutidos na `QImage` (título da janela, tela, XY lógico, lista de sub-geometrias/DPR) | 3,8 KB |
| `src/OcrManager.*` | Worker Tesseract em thread separada, catálogo de idiomas, fallback, timeout de 30 s, reconhecimento com idioma temporário | 25 KB |
| `src/ShortcutActions.*` | 10 ações globais (`KGlobalAccel`) | 6 KB |
| `src/SpectacleDBusAdapter.*` + `dbus/org.kde.Spectacle.xml` | Adaptador D-Bus e sinais de sucesso/falha | 17 KB |
| `src/PlasmaVersion.*`, `TesseractCompatibility.h`, `DebugUtils.h` | Utilidades | pequenos |
| `src/Platforms/PlatformLoader.*` | Escolhe backend de imagem/vídeo; variáveis `SPECTACLE_IMAGE_PLATFORM` / `SPECTACLE_VIDEO_PLATFORM` | 3,6 KB |
| `src/Platforms/ImagePlatform.h`, `ImagePlatform.cpp` | Interface de captura: modos, shutter, sinais | 2 KB |
| `src/Platforms/ImagePlatformKWin.*` | Backend Wayland/KWin via `org.kde.KWin.ScreenShot3` | 23 KB |
| `src/Platforms/ImagePlatformXcb.*` | Backend X11 via XCB/XFixes/RandR, cursor, drop shadow, clique | 30 KB |
| `src/Platforms/VideoPlatform.*` | Interface de gravação: modos, formatos, estados, tempo | 7,6 KB |
| `src/Platforms/VideoPlatformWayland.*` | Gravação via KWin queryWindowInfo + `zkde_screencast_unstable_v1` + PipeWire | 20 KB |
| `src/Platforms/screencasting.*` | Cliente Wayland do protocolo KDE de screencasting (versão 5) | 5,8 KB |
| `src/Platforms/PlatformNull.*` | Backends nulos (sem captura / sem gravação em X11) | 3,9 KB |
| `src/Platforms/ImagePlatform.cpp` | Implementação base | 0,3 KB |
| `src/Gui/SpectacleWindow.*` | Janela base `QQuickView`: sincronização de visibilidade/título/annotating, títulos (countdown, `Unsaved*`), menus, diálogos de cor/fonte, atalhos de teclado | 23 KB |
| `src/Gui/CaptureWindow.*` | Janela fullscreen por tela para a seleção de região; overlay; `allExposed`; transparente para input em gravação | 9,4 KB |
| `src/Gui/ViewerWindow.*` | Janela de visualização/edição/player; tamanho salvo; arrastar e soltar; atalhos Save/Save As/Copy/Print | 10 KB |
| `src/Gui/Selection.*`, `SelectionEditor.*` | Modelo e controlador de seleção retangular (8 alças, teclado, mouse, lupa, release-to-capture, double-click) | 35 KB |
| `src/Gui/InlineMessageModel.*` | Modelo de mensagens inline (sucesso, erro, cópia, OCR, QR, salvamento), botões e timeouts | 7,8 KB |
| `src/Gui/TextContextMenu.*` | Menu de contexto para campos de texto (copiar/colar/selecionar tudo etc.) | 6 KB |
| `src/Gui/OptionsMenu.*`, `ScreenshotModeMenu.*`, `RecordingModeMenu.*`, `ExportMenu.*`, `HelpMenu.*`, `SpectacleMenu.*` | Menus Qt Widgets ancorados nos botões QML | 35 KB |
| `src/Gui/SettingsDialog/*` | Diálogo de Preferências (KConfigDialog) com 4 páginas: General, Image Saving, Video Saving, Shortcuts; `.ui`, `.kcfg`, seletor de idiomas OCR, combo de formatos de vídeo | ~72 KB |
| `src/Gui/*.qml` | 46 arquivos: `DialogPage`, `CaptureOverlay`, `ViewerPage`, `ScreenshotView`, `RecordingView`, `AnnotationEditor`, `AnnotationsToolBarContents`, `AnnotationOptionsToolBarContents`, ações, menus flutuantes, controles | 4.319 linhas |
| `tests/FilenameTest.cpp` | Único teste automatizado: strings, tokens de data, título de janela, numeração, combinações | 6 KB |
| `kconf_update/*` | 5 migrações de configuração (24.02.0 e 24.05.2) | ~12 KB |
| `desktop/` | `.desktop` (ações, traduções de nome/comentário/palavras-chave), AppStream, `spectacle.notifyrc` (5 eventos) | ~99 KB |
| `dbus/` | XML de introspecção e service file | 13,6 KB |
| `icons/` | Ícone SVG + 3 WebP animados de gravação (16 KB, 212 KB, 67 KB) | ~300 KB |
| `po/` | 58 idiomas, incluindo `pt_BR` | — |

### 1.3 Arquitetura em runtime

```mermaid
flowchart TB
  subgraph Entrada["Entradas"]
    CLI["CLI (23 opções)"]
    DBUS["D-Bus org.kde.Spectacle"]
    GA["Atalhos globais KGlobalAccel"]
    DESK["Desktop Actions"]
    QMLUI["Cliques/atalhos na UI QML"]
  end

  subgraph Core["SpectacleCore (singleton)"]
    START["StartMode: Gui / DBus / Background"]
    DELAY["Timer de atraso + Unity Launcher"]
    STATE["Estado: videoMode, m_lastGrabMode, m_returnToViewer, URLs"]
  end

  subgraph Plataformas["Plataformas"]
    IMG["ImagePlatform
KWin ScreenShot3 | XCB | Null"]
    VID["VideoPlatform
Wayland (KWin+PipeWire) | Null"]
  end

  subgraph Janelas["Janelas Qt Quick"]
    CAP["CaptureWindow(s) — CaptureOverlay.qml"]
    VIEW["ViewerWindow — ViewerPage.qml
ScreenshotView / RecordingView"]
    DLG["ViewerWindow(Dialog) — DialogPage.qml"]
  end

  subgraph Servicos["Serviços"]
    EXP["ExportManager
imagem, vídeo, temp, KIO, clipboard, QR, print"]
    ANN["KQuickImageEditor
AnnotationDocument"]
    OCR["OcrManager (Tesseract)"]
    CFG["Settings (KConfig spectaclerc)"]
    NOTIF["KNotification / KStatusNotifierItem"]
    MENUS["Menus Qt Widgets
Export/Options/Modes/Help"]
    SET["SettingsDialog (Qt Widgets)"]
  end

  CLI --> START
  DBUS --> START
  DESK --> CLI
  GA --> START
  QMLUI --> STATE
  START --> DELAY --> IMG
  START --> VID
  IMG -->|newScreenshotTaken / newCroppableScreenshotTaken| STATE
  STATE --> CAP
  STATE --> VIEW
  STATE --> DLG
  CAP -->|SelectionEditor.accepted| STATE
  VID -->|regionRequested| CAP
  VID -->|recordingSaved| EXP
  IMG --> ANN
  ANN -->|renderToImage| EXP
  STATE --> ANN
  STATE --> OCR --> EXP
  VIEW --> MENUS
  DLG --> SET
  SET --> CFG
  VIEW --> NOTIF
```

**Ciclo de vida:** processo único; `KDBusService(Unique)` registra `org.kde.Spectacle`; uma segunda chamada é encaminhada via `activateRequested` (argumentos + diretório) ou `activateActionRequested`. `--new-instance` ignora o registro D-Bus e cria outro processo. `QEventLoopLocker` mantém o app vivo enquanto há gravação em andamento, notificações abertas ou OCR em andamento.

### 1.4 Modos de início e linha de comando

`SpectacleCore::activate` decide o modo:

- **Gui** (padrão): se não há GUI, executa `launchAction` (padrão: captura retangular); se já há GUI, aplica `printKeyRunningAction`:
  - `TakeNewScreenshot` (padrão), `StartNewInstance` (executa `--new-instance`), `FocusWindow` (levanta/foca a janela existente; escondido na UI em Wayland).
- **Background** (`-b`): captura e sai sem GUI (com notificação, salvo `-n`).
- **DBus** (`-s`): iniciado por ativação D-Bus; executa a ação e sai sem GUI.
- `-g`, `-l` ou `-E` forçam **Gui** (precedência sobre `-b`/`-s`).
- Se houver gravação em andamento, qualquer nova ativação (inclusive atalhos) **finaliza a gravação** e retorna (limitação conhecida registrada em bug KDE).

**As 23 opções do snapshot** (todas precisam existir com o mesmo nome curto/longo e semântica):

| Curta | Longa | Argumento | Efeito |
|---|---|---|---|
| `-f` | `--fullscreen` | — | Captura toda a área de trabalho (padrão no modo background) |
| — | `--scaled` | — | Só com `-f`: todas as telas escaladas para o mesmo tamanho; avisa se usado sozinho |
| `-m` | `--current` | — | Monitor atual |
| `-a` | `--activewindow` | — | Janela ativa |
| `-u` | `--windowundercursor` | — | Janela sob o cursor, incluindo pais de menus pop-up |
| `-r` | `--region` | — | Região retangular interativa |
| `-R` | `--record` | `mode` | Grava: `r`/region, `s`/screen, `w`/window; inválido → aviso e sai; implica videoMode |
| `-l` | `--launchonly` | — | Abre a GUI sem capturar (DialogPage) |
| `-g` | `--gui` | — | Força modo GUI |
| `-b` | `--background` | — | Captura e sai sem GUI |
| `-s` | `--dbus` | — | Modo de ativação D-Bus |
| `-n` | `--nonotify` | — | Em background, não mostra notificação (espera 250 ms se copiar imagem) |
| `-o` | `--output` | `fileName` | Em background, salva no arquivo; em gravação, define saída se extensão de vídeo válida |
| `-d` | `--delay` | `delayMsec` | Atraso em ms (background/uso direto; inválido → 0) |
| `-c` | `--copy-image` | — | Em background, copia imagem (a menos que `-o` também seja usado) |
| `-C` | `--copy-path` | — | Em background, copia caminho do arquivo |
| `-w` | `--onclick` | — | Espera clique antes de capturar; invalida delay; só onde `OnClick` é suportado |
| `-i` | `--new-instance` | — | Nova instância GUI sem registrar no D-Bus |
| `-p` | `--pointer` | — | Inclui ponteiro na captura (background) / gravação |
| `-e` | `--no-decoration` | — | Exclui decorações da janela |
| `-S` | `--no-shadow` | — | Exclui sombra da janela |
| `-E` | `--edit-existing` | `existingFileName` | Abre imagem existente no editor (anotação); arquivo inexistente → ignora e segue fluxo normal |
| `-k` | `--release-capture` | — | Aceita seleção de região ao soltar o botão (clique-e-solta) |

> **Legado:** o Spectacle 6.8.4 instalado ainda aceita `-t`, `--transientonly` (captura só o pop-up, sem o pai). O snapshot 6.8.80 removeu a opção e unificou o comportamento em `-u`. A CLI Rust deve decidir explicitamente: aceitar `-t` como alias documentado (com aviso de depreciação) ou rejeitar com mensagem clara. Recomendo aceitar por uma versão para não quebrar scripts existentes.

**Defaults por modo** (de `SpectacleCore::activate`):

| Configuração | Gui / DBus | Background |
|---|---|---|
| Ação de captura | `launchAction` ou opção CLI de captura | Sempre captura; modo padrão `AllScreens` se nenhum modo CLI |
| Delay | `captureDelay` (s) ou `-d`; `-w`/captureOnClick = -1 | `-d` ou 0 |
| Decoração | `includeDecorations` && !`-e` | !`-e` |
| Sombra | `includeShadow` && !`-S` | !`-S` |
| Ponteiro | `includePointer` ou `-p` | `-p` |
| Vídeo + ponteiro | `videoIncludePointer` ou `-p` | `-p` |

**Ações automáticas de exportação** (`autoExportActions`):

- **Gui:** `autoSaveImage` → Save; `clipboardGroup=PostScreenshotCopyImage` → CopyImage (não em vídeo); `PostScreenshotCopyLocation` → CopyPath (se salvou).
- **Background/DBus:** garante pelo menos Save **ou** CopyImage; `-o` em background implica Save; em gravação, sempre Save; CopyPath só se houver Save.

### 1.5 Captura de imagem

**Seleção de backend** (`PlatformLoader`):

1. `SPECTACLE_IMAGE_PLATFORM` (teste) pode forçar `ImagePlatformKWin`, `ImagePlatformXcb` (se `WITH_X11`) ou `ImagePlatformNull`.
2. `ImagePlatformKWin::isAvailable()` = serviço D-Bus `org.kde.KWin.ScreenShot3` registrado.
3. Se `KWindowSystem::isPlatformX11()` e `XDG_SESSION_TYPE != wayland` → XCB.
4. Caso contrário → `ImagePlatformNull` (captura falha com mensagem).

No Wayland sem KWin (fora do Plasma), `Main.cpp` bloqueia com erro (requisito atual do Spectacle; não é suportado com outros compositores).

**Modos de captura** (`ImagePlatform::GrabMode`):

| Modo | KWin ScreenShot3 | XCB | Como aparece na UI |
|---|---|---|---|
| `PerScreenImageNative` (região retangular) | Captura cada tela com `NativeSize`, depois `CaptureOverlay` cobre todas as telas e recorta | Captura a tela toda (ou combina) e o overlay recorta | "Rectangular Region" |
| `AllScreens` | `CaptureWorkspace` (ou meta de `CaptureScreen` para capturável) | `grabAllScreens` | "All Screens" (ou "Full Screen" sem `CurrentScreen`) |
| `AllScreensScaled` | `CaptureWorkspace` sem `NativeSize` | `grabAllScreens(crop=true)` | Exposto só se o backend declarar suporte; KWin anuncia com >1 tela; XCB não anuncia — acessível por CLI `-f --scaled` |
| `CurrentScreen` | `CaptureActiveScreen` | Tela sob o cursor | "Current Screen" (só se suportado; XCB só com >1 tela) |
| `ActiveWindow` | `CaptureActiveWindow` | EWMH `_NET_ACTIVE_WINDOW` | "Active Window" |
| `WindowUnderCursor` / `TransientWithParent` | `CaptureInteractive(Window, flags)` (KWin escolhe a janela; 60 s de timeout) | `getWindowUnderCursor` + pai transiente | "Select Window" no Wayland; "Window Under Cursor" no X11 |

**Flags KWin ScreenShot3:** `IncludeCursor=0x1`, `IncludeDecoration=0x2`, `NativeSize=0x4`, `IncludeShadow=0x8`. O backend sempre envia `NativeSize` (exceto `AllScreensScaled`).

**Detalhes do backend KWin:**

- Métodos D-Bus: `CaptureArea(x,y,w,h,flags)`, `CaptureInteractive(kind, flags)`, `CaptureScreen(screenName, flags)`, `CaptureActiveWindow(flags)`, `CaptureActiveScreen(flags)`, `CaptureWorkspace(flags)`; retorno = `(fd, metadata)` onde metadata traz `width`, `height`, `stride`, `format` (enum `QImage::Format`), `scale`, `caption`, `screen`, `type`.
- Timeout: 4 s para métodos normais, 60 s para `CaptureInteractive`; erro `org.kde.KWin.ScreenShot3.Error.Cancelled` → cancelamento; outros erros são anexados à mensagem.
- Imagem é lida via `mmap` do fd e `munmap` assíncrono; DPR aplicado; `logicalXY` calculado pela posição lógica da tela; título e nome da tela guardados em metadados.
- **Multi-monitor:** `takeScreenShotWorkspace` e `takeScreenShotCroppable` consultam cada `QScreen`, capturam com `CaptureScreen`, e combinam com `combinedImage`: se todos os DPRs são iguais, compõe numa imagem com DPR máximo; caso contrário, usa `ceil(maxDpr)`, preenche transparente, desenha cada tela na posição lógica × DPR final e guarda `subGeometryList` (x,y,w,h,dpr por tela). Na exportação, `scaledImageFromSubGeometry` reescala para o maior DPR que intersecta o recorte (com `FastTransformation` quando o DPR da imagem é múltiplo do maior DPR, senão suave).
- **Flags de imagem:** `includePointer`, `includeDecorations`, `includeShadow`; cursor e sombra vêm do KWin.

**Detalhes do backend XCB:**

- Captura via `xcb_image_get` do drawable/root/janela; conversão de profundidades 1/16/24/30 bits; `_NET_WM_PID`/árvore de janelas para achar janela sob cursor e pai transiente; `XFixes` para compor o cursor; `RandR` para monitores; `QX11Info`/EWMH para janela ativa.
- Sombra aproximada com `QGraphicsDropShadowEffect` (blur 20 px, offset 0, margem 40 px); decorações via geometria/atributos X.
- **On-click shutter:** `xcb_grab_pointer` com cursor de mira; clique 1 captura; cliques 2/3/4/5 cancelam/reiniciam; filtro nativo de eventos XCB.
- `supportedShutterModes = Immediate | OnClick`.
- **KWin não suporta OnClick** (só immediate/interativo): `SpectacleCore` cai para tela inteira quando `-w` não é suportado.

**Tempos e atraso:**

- `timeout < 0` ou backend sem `Immediate` + com `OnClick` → esconde janelas e arma captura por clique.
- Atraso > 0 → `QVariantAnimation` de 1 ms (duração = timeout) atualiza `captureTimeRemaining`/`captureProgress`, título da janela ("Ns"), progresso no Unity Launcher via sinal D-Bus `com.canonical.Unity.LauncherEntry.Update`, esconde janelas quando faltam ≤ 500 ms e minimiza; ao terminar, captura.
- Em X11, aplica mínimo de 200 ms (Plasma < 5.27.4 com compositing) ou 50 ms (XCB) para evitar artefatos/segfault; no KWin puro não há esse mínimo.

### 1.6 Região retangular, overlay e seleção

Quando a captura é retangular, o backend devolve `newCroppableScreenshotTaken(image)`; `SpectacleCore`:

1. limpa mensagens, URL de edição e anotações; define a imagem base; guarda a imagem para exportação; atualiza timestamp; `setVideoMode(false)`;
2. cria uma `CaptureWindow` **por tela** (modo `Image`), fullscreen, frameless, sem sombra, com `MaximizeUsingFullscreenGeometryHint` e tag Wayland `xdg_toplevel` = `region-editor`;
3. quando todas as janelas estão expostas (`allExposed`), chama `SelectionEditor::reset()` (necessário para DPRs corretos no Wayland);
4. o overlay (`CaptureOverlay.qml`) desenha a imagem capturada como fundo (via `AnnotationEditor`), máscaras de escurecimento (0,25 sem seleção; 0,5 com seleção; cor preta ou branca conforme `useLightMaskColor`), retângulo tracejado, 8 alças, lupa, rótulo de tamanho, dicas e três barras flutuantes.

**Seleção (`SelectionEditor`):**

- Coordenadas lógicas globais; DPR = maior DPR entre as janelas de captura; `screensRect` = união das geometrias lógicas.
- Localizações: `None`, `Outside`, `Inside`, 8 alças (`TopLeft`, `Top`, `TopRight`, `Left`, `Right`, `BottomLeft`, `Bottom`, `BottomRight`); `FollowMouse` é alias de `Outside` para a lupa.
- Alça: raio 9 px (mouse) / 12 px (toque); distância mínima entre alças 20 px; espaço mínimo para arrastar com alças 4×raio + 2×20.
- **Mouse:**
  - fora de seleção: inicia nova seleção (arrasta em qualquer direção);
  - dentro: move a seleção, limitada a `screensRect`;
  - alças: redimensiona (cantos mantêm o canto oposto; lados mantêm o outro eixo);
  - botão direito: limpa a seleção;
  - duplo clique com botão esquerdo dentro (ou seleção vazia): aceita;
  - soltar botão esquerdo fora quando `useReleaseToCapture` ou `-k`: aceita.
- **Teclado:** Enter/Return aceita; setas movem 15 px lógicos (Shift = 1 pixel físico); Alt + setas redimensionam; Shift também liga a lupa; Esc/cancelar segue `SpectacleWindow` (cancela captura; retorna ao viewer ou fecha se não havia viewer).
- **Lupa:** modos `Never`, `Always`, `While holding Shift` (padrão); segue o mouse fora da seleção, ou a alça/borda ativa; renderizada com zoom de pixels e posicionada dentro de `screensRect`.
- **Memória da seleção:** `rememberSelectionRect` = `Never` | `Always` (persiste em `selectionRect` no `spectaclerc`) | `UntilClosed` (padrão; vive enquanto a instância/janela existir).
- **Seleção vazia + Enter/duplo clique:** aceita a área inteira de `screensRect`.

**UI do overlay (`CaptureOverlay.qml`, 1.006 linhas):**

- Máscaras superior/inferior/esquerda/direita; `DashedOutline`; 8 `Handle`s; lupa; rótulo de tamanho (`SizeLabel`: `largura×altura` em pixels físicos da seleção); dica "Click and drag to make a selection."; dica do modo crop ("Click and drag... Double click... Right click...") quando a seleção está vazia e a ferramenta de anotação está ativa.
- **Barra principal flutuante** (posição inferior central; some/desloca quando colide com alças ou barra final; arrastável e lembra posição):
  - quando não há seleção: rótulo de tamanho + (modo imagem) Aceitar, Cancelar, Salvar, Salvar como, Copiar, Extrair Texto (se OCR disponível), Exportar; (modo vídeo) Gravar, Cancelar; + separador + menus "Nova captura", "Nova gravação", "Opções".
  - A barra de finalização (com seleção) repete as ações de imagem ou, em vídeo, Gravar/Cancelar.
- **Barra de anotações** (aparece quando há loader de anotações; fica no topo/centro da seleção ou da tela dominante; arrastável): 13 botões — None, Crop, Select, Freehand, Highlighter, Line, Arrow, Rectangle, Ellipse, Pixelate, Blur, Text, Number; no overlay de região o botão Crop funciona como None (`isFullscreenCapture`), pois a própria seleção já define o recorte.
- **Barra de opções da ferramenta** (aparece ancorada à barra de anotações quando a ferramenta/seleção tem opções): Stroke (checkbox + largura 0–99 px + cor), Fill (checkbox + cor), Strength (slider 0–1), Font (botão com "Npt Família Estilo" + cor), Number (spin de -99 até max(999, número+1)), Shadow (checkbox). Texto selecionado usa as opções do item selecionado; demais usam as da ferramenta.
- Comportamento de "permite barras": só quando não está gravando, não há arraste/botão pressionado, e (mouse sobre área vazia, ou seleção não vazia, ou menu aberto). Durante gravação de região, o overlay vira **transparente para input**, sempre no topo, em layer overlay, com o contorno tracejado da região; a barra principal some.
- Atalhos na janela de captura: Save, Save As, Copy, Print; Ctrl+Shift+, (Preferences) via QML Shortcut; Esc/Close/Quit e Ctrl+N/Help via `SpectacleWindow::keyReleaseEvent`.

### 1.7 Anotação (KQuickImageEditor 0.7)

O editor é um **documento de anotações vetoriais + efeitos de imagem** com pilha de histórico (`AnnotationDocument`), renderizado por `AnnotationViewport`. O Spectacle apenas orquestra: `SpectacleCore.annotationDocument` é um `AnnotationDocument`; `AnnotationEditor.qml` contém `AnnotationViewport` + `TextTool` + `AnnotationSelectionTool` + `HoverOutline`; `ScreenshotView.qml` contém `AnnotationEditor` + `CropTool`; o overlay contém `AnnotationEditor` para pré-visualizar/editar a região antes de aceitar.

- **Sincronização:** `AnnotationDocument::repaintNeeded` agenda `m_annotationSyncTimer` (400 ms, single-shot); ao disparar, `renderToImage()` gera a imagem composta, grava `logicalXY` e envia ao `ExportManager`. `syncExportImage()` força o sync antes de salvar/copiar/imprimir/OCR/arrastar.
- **Histórico:** `undoStackDepth`, `redoStackDepth`, `undo()`, `redo()`, `clearAnnotations()`, `cropCanvas(rect)` (esconde itens fora do recorte e recorta a imagem), `deleteSelectedItem()`, `selectItem(rect)`, `deselectItem()`, `selectedItem`.
- **Ferramentas (13):**

| Ferramenta | Opções (KQuickImageEditor) | Defaults de referência |
|---|---|---|
| None | — (permite arrastar/pan) | — |
| Crop (meta) | Geometria + proporção | ajuda na tela; Enter/duplo clique aplica; Esc/botão direito limpa |
| Select (meta) | Geometria do item selecionado | habilita só com `undoStackDepth > 0`; 8 alças, mover/redimensionar; Delete apaga |
| Freehand | Stroke + Shadow + Transform | largura 4, vermelho, sombra on |
| Highlighter | Stroke + Transform | largura 20, amarelo |
| Line | Stroke + Shadow + Transform | largura 4, vermelho, sombra on; Shift = 45° |
| Arrow | Stroke + Shadow + Transform | largura 4, vermelho, sombra on; Shift = 45° |
| Rectangle | Stroke + Shadow + Fill + Transform | largura 2, contorno preto, preenchimento vermelho, sombra on; Shift = quadrado/diagonal, Ctrl = a partir do centro |
| Ellipse | Stroke + Shadow + Fill + Transform | idem retângulo |
| Pixelate | Strength + Transform | força 0,25; Shift/Ctrl como retângulo |
| Blur | Strength + Transform | força 0,25; Shift/Ctrl como retângulo |
| Text | Font + Text + Shadow + Translate | edição inline com cursor; fonte/cor/sombra; Enter/edição confirmam |
| Number | Fill + Shadow + Font + Number + Translate | número começa em 1; fill vermelho, fonte preta, sombra on |

- **Opções visíveis:** Stroke (on/off, largura 0–99 px — 0 permitido quando há Fill, cor com alpha), Fill (on/off, cor), Strength (0–1), Font (diálogo de fonte + cor), Number (−99…999+), Shadow (on/off).
- **Diálogos:** `QColorDialog` com canal alpha (stroke/fill/font), `QFontDialog` não modal (workaround de bug do plasma-integration; normaliza estilos "Regular/Normal/Book/Roman" para vazio). Aplicam ao item selecionado quando Select (ou Text com item selecionado), senão à ferramenta; alterações em item selecionado são commitadas com timer de 250 ms.
- **Atalhos:** Undo/Redo (Ctrl+Z / Ctrl+Shift+Z / equivalentes da plataforma), Ctrl+wheel e pinch para zoom (0,25×–8×; passos 0,25/0,5/1), Ctrl++ / Ctrl+- no viewer em modo anotação; pan arrastando com ferramenta None; zoom automático "fit" quando não está anotando.
- **CropTool:** caixa com 8 alças + overlay 0,5; arrastar no fundo cria nova área; proporção opcional; Enter/duplo clique aceita; Esc/botão direito limpa; `cropCanvas` entra no histórico.
- **TextTool:** edição inline sobre o item; texto plano (sem rich text); Delete dentro do texto apaga caractere (se vazio, apaga o item); commit por timer/edição; menu de contexto de texto (copiar/colar/selecionar tudo).
- **Seleção:** `AnnotationSelectionTool` desenha 8 alças, permite mover, redimensionar (Shift/Ctrl/Alt conformes da biblioteca), hover outline; Delete/Backspace remove o item selecionado via `AnnotationViewport`.
- **Fora do escopo de UI do Spectacle:** `applyColorAdjustment` existe na biblioteca (matriz 4×4 + gamma) mas não é exposto em nenhuma tela do Spectacle.

### 1.8 Exportação, clipboard, arquivos e QR

`ExportManager` é um singleton com `QImage saveImage`, timestamp, arquivo temporário e `QTemporaryDir`.

**Ações (`ExportManager::Action`):** `Save`, `SaveAs`, `CopyImage`, `CopyPath`, `UserAction`; máscaras `AnySave`, `AnyAction`.

**Diretórios e arquivos temporários:**

- Diretório de trabalho: `/tmp/Spectacle.XXXXXX` (ou `$TMPDIR`), com `lockfile` (`QLockFile`); diretórios antigos `Spectacle.??????` sem lock são removidos em background ao criar o primeiro temp.
- Imagem não modificada é considerada "não salva em temp"; qualquer `setImage` remove o temp anterior e marca `imageSavedNotInTemp=false`.
- `tempSave()`: gera nome pelo template + sufixo do formato preferido; se já existe, auto-incrementa (`-1`, `-2`, …); grava com `QSaveFile`; permissão final **somente leitura do dono** (`ReadUser`).
- Vídeo é gravado primeiro em `Spectacle.XXXXXX/<nome-relativo>` e depois **movido** para `Videos/Screencasts` (ou copiado se não veio de temp).

**Templates de nome** (`formattedFilename`):

- `<title>` → título da janela (substitui `/` por `_`); se vazio, remove o placeholder e separadores vizinhos (preservando texto antes/depois, sem quebrar subpastas).
- Tokens de data/hora via `QLocale::system().toString`: `<d>`, `<dd>`, `<ddd>`, `<dddd>`, `<M>`, `<MM>`, `<MMM>`, `<MMMM>`, `<yy>`, `<yyyy>`, `<H>`, `<HH>`, `<m>`, `<mm>`, `<s>`, `<ss>`, `<z>`, `<zz>`, `<zzz>`, `<AP>`, `<A>`, `<ap>`, `<a>`, `<Ap>`, `<aP>`, `<t>`, `<tt>`, `<ttt>`, `<tttt>`, `<UnixTime>`; manuais: `<h>`, `<hh>` (12 h com AM/PM).
- `<#>`, `<##>`, `<###>`… → numeração sequencial: procura no diretório (ou subpasta do template) o maior número que casa com o padrão e usa o próximo, com zeros à esquerda conforme quantidade de `#`.
- Remove barras duplicadas, barras iniciais/finais; resultado vazio → "Screenshot"; trunca para **230 caracteres** (255 − 20 contador − 5 extensão).
- Auto-incremento quando o arquivo já existe: `base-1.ext`, `base-2.ext`, …; overflow aleatório `OVERFLOW-N`.
- Defaults: `Screenshot_<yyyy><MM><dd>_<HH><mm><ss>` em `~/Imagens/Capturas de tela` (nome da pasta traduzido **uma única vez** e persistido) e `Screencast_<...>` em `~/Vídeos/Screencasts`.

**Formatos e qualidade:**

- Preferência de imagem na UI: **PNG** ("Lossless, high compatibility"), **JPEG** ("Lossy, high compatibility"), **WebP** ("Lossy or lossless, fair compatibility"), **AVIF** ("Lossy or lossless, low compatibility"), **JXL** ("Lossy or lossless, low compatibility"), cada um habilitado só se o handler correspondente existir.
- Qualidade de compressão 0–100 (padrão 90) para formatos com perda; PNG usa compressão fixa 50 (e não mostra controle de qualidade). Formatos sem controle de qualidade (PNG, EXR e outros detectados via `QImageWriter::supportsOption(Quality)`) desabilitam slider/spinner.
- "Salvar como" lista **todos os MIME types suportados por `QImageWriter`** no ambiente (png, jpeg, webp, avif, jxl, tiff, bmp etc. conforme plugins instalados).
- Ao salvar, `scaledImageFromSubGeometry` reescala a imagem para o DPR original mais alto que intersecta o recorte (ver 1.5).

**Salvamento:**

- Local: cria diretório se preciso; `QSaveFile` atômico; adiciona a `KRecentDocument`; atualiza `lastImageSaveLocation` (e `lastImageSaveAsLocation` em Save As).
- Remoto: KIO (`ListJob`/`MkpathJob`/`FileCopyJob` via arquivo temporário local); erros específicos para criar pasta, abrir, escrever, upload.
- Vídeo: `SaveAs` com filtro MIME do vídeo; `Move`/copy via KIO; "mesmo caminho" conta como salvo.

**Clipboard:**

- Copiar imagem: gera bytes no formato preferido; se já salvou no mesmo formato, reaproveita os bytes; define `image/<formato>` (primeiro), `setImageData` (QImage sem compressão), `x-kde-force-image-copy` (para o Klipper), `application/x-kde-suggestedfilename`; se já possui a mesma imagem no clipboard, evita recopiar; usa modo assíncrono.
- Copiar caminho: se não salvou, usa `tempSave()` e copia o caminho local; se salvou, copia o caminho salvo; também copia automaticamente após salvar quando `clipboardGroup=PostScreenshotCopyLocation` (independentemente de CopyPath explícito).
- Vídeo: copia caminho local/remoto.

**QR code automático:**

- Após nova captura (Gui/DBus; não em background) e ao abrir imagem existente, `Prison::ImageScanner::scan` roda em background; se texto → mensagem inline positiva com URLs transformadas em links (`http/https/ftp/file`) e texto escapado; se binário → "Found QR code with binary content."; a mensagem tem botão de copiar o conteúdo (texto/URL/binário como `application/octet-stream`).

**Impressão:** `QPrintDialog` de alta resolução; `doPrint` desenha a imagem escalada mantendo proporção e centralizada; erro se o painter não iniciar.

**Arrastar e soltar:** `ViewerWindow::startDrag` força sync, salva temp (imagem) ou usa o vídeo atual, monta `QMimeData` com URL do arquivo + `application/x-kde-suggestedfilename`, exporta URLs via portal (`KUrlMimeData::exportUrlsToPortal`), usa miniatura 256 px (imagem) ou ícone de vídeo; `exec(Qt::CopyAction)`. O arraste da janela do viewer também move a janela quando não está anotando.

**Mensagens inline e notificações:**

- Inline (topo do viewer/overlay/dialog): tipos Information/Positive/Error/Warning, subtipos Save/Copy/Share/Scan/OCR/Generic; ações OpenContainingFolder, Copy, Busy/spinner, Close; timeouts (Delay 200 ms antes de mostrar; Timeout 10 s para cópia/OCR); mensagens de "Saving image…", "Copying image to clipboard…" com spinner.
- Notificação de sistema (KNotification): eventos `newScreenshotSaved` e `recordingSaved`; títulos pelo modo; texto com nome do arquivo e link para pasta (Dolphin `#select=arquivo`); ações "Open" (KIO OpenUrlJob) e "Annotate" (abre `--new-instance -E arquivo`); URLs anexadas; `QEventLoopLocker` mantém o processo vivo até a notificação expirar (10 s screenshot; OCR 180 s para manter ação no histórico).
- Em background/DBus sem GUI: `-n` → `allDone()` imediato (250 ms se copiou imagem); senão espera a notificação; em DBus, emite `ScreenshotTaken`/`RecordingTaken` ou `ScreenshotFailed`/`RecordingFailed`.

**Fluxos de "quando sair":**

- `quitAfterSaveCopyExport` + ação de usuário com Save/Copy/SaveAs → fecha janelas; `m_returnToViewer` controla se cancelar volta ao viewer ou encerra o app.
- `closeAfterOcr` (OCR): após extrair texto, desabilita Save/CopyPath/CopyImage do auto-export, marca `quitAfterOcr`, fecha janelas após notificação (mas mantém o app para a notificação/ação "Open in Text Editor").
### 1.9 Gravação de tela

**Estados** (`VideoPlatform::RecordingState`): `NotRecording` → `Recording` → `Rendering` → `Finished` (e volta a `NotRecording`). O tempo gravado é atualizado a cada 1 s por `QBasicTimer` a partir de `QElapsedTimer`; `isRecording()` só é verdadeiro em `Recording`.

**Modos** (`VideoPlatform::RecordingMode`): `Region`, `Window`, `Screen` (rótulos na UI: "Rectangular Region", "Window", "Full Screen").

**Formatos** (`VideoPlatform::Format`) e suporte a áudio:

| Formato | Extensão | Encoder KPipeWire | Áudio | Rótulo UI |
|---|---|---|---|---|
| `WebM_VP9` | `.webm` | VP9 | Sim (Opus previsto) | "WebM/VP9" (padrão) |
| `MP4_H264` | `.mp4` | H.264 Main ou Baseline | Sim (AAC previsto) | "MP4/H.264" |
| `WebP` | `.webp` | WebP animado | Não | "Animated WebP (better than GIF)" |
| `Gif` | `.gif` | GIF | Não | "GIF (compatible, but inefficient)" |

Os formatos suportados vêm dos encoders sugeridos pelo `PipeWireRecord`; os checkboxes de áudio ficam desabilitados com a mensagem "The selected video format does not support audio." quando o formato preferido não suporta áudio, e os valores salvos não são enviados nesse caso.

**Pipeline (Wayland/KWin):**

1. `VideoPlatformWayland` inicializa `Screencasting` (protocolo Wayland `zkde_screencast_unstable_v1`, versão 5) e `PipeWireRecord`; suporta `Screen | Window | Region` apenas se o protocolo Wayland estiver disponível e o recorder existir.
2. Sem opções de seleção:
   - **Region:** emite `regionRequested` → `SpectacleCore` abre o overlay de captura em modo vídeo; ao aceitar, chama `startRecording(output, Region, {rect}, includePointer)`.
   - **Screen/Window:** chama `org.kde.KWin.queryWindowInfo` (D-Bus) para o usuário escolher interativamente janela ou tela; para Screen, escolhe a `QScreen` que contém a posição do cursor (fallback: centro da geometria retornada); para Window, usa o `uuid` retornado.
3. **Antes de gravar:** minimiza janelas visíveis que intersectam a área capturada (fecha fullscreen antes de minimizar), exceto quando a janela selecionada é o próprio Spectacle; calcula `frameBytes = w × h × 4` e um número máximo de frames pendentes = `max(3, 0.75 × memória_física_disponível / frameBytes)` (ou 50 se memória indisponível), reavaliado a cada 5 s.
4. Cria o stream:
   - Screen: `stream_output(wl_output, cursorMode)`;
   - Window: `stream_window(uuid, cursorMode)`;
   - Region: `stream_region(x, y, w, h, scaling, cursorMode)` com `x=ceil(x)`, `y=ceil(y)`, `w=max(1, floor(right)−x)`, `h=max(1, floor(bottom)−y)`; `scaling=0` se o compositor suporta auto-scale (versão ≥ 5), senão o maior DPR entre as telas intersectadas.
   - Cursor: `Embedded` se incluir ponteiro, senão `Hidden`.
5. Quando o stream emite `created(nodeId)`: define o node no `PipeWireRecord`, escolhe encoder pelo formato preferido (ou pela extensão do arquivo de saída, se fornecido), define saída, áudio (sistema/microfone apenas se o formato suportar) e inicia; estado → `Recording`.
6. **Saída:** se não há arquivo de saída, gera nome com template de vídeo no diretório de vídeos e usa `tempVideoUrl` (arquivo dentro de `Spectacle.XXXXXX`, mantendo o nome relativo); cria diretórios; se há saída explícita, precisa ser arquivo local e ter formato reconhecido.
7. Stream fechado inesperadamente: finaliza a gravação e emite `recordingFailed` com mensagem específica para tela/janela/região ("The stream closed because ... changed in a way that disrupted the recording."). `UserCancel` do `queryWindowInfo` → `recordingCanceled`.
8. `finishRecording()` → `m_recorder->stop()`; `PipeWireRecord` passa por `Rendering` → `Idle`; `recordingSaved(fileUrl)` → `ExportManager::exportVideo(autoExportActions() | Save, fileUrl, videoOutputUrl())`, que move o arquivo de temp para `Videos/Screencasts` (ou destino escolhido). Em seguida o viewer mostra o vídeo e dispara notificação.
9. Enquanto grava, o `SpectacleCore`:
   - cria `KStatusNotifierItem` (categoria SystemServices, sem ações padrão) com título "Spectacle is Recording" ou "... with Sound"; clique no ícone → `finishRecording()`; ícones WebP animados: `256-status-media-recording-started.webp` (introdução) e depois `256-status-media-recording-pulse.webp` pulsando com pausas em `256-status-media-recording.webp`; se Qt não suportar WebP animado, mostra aviso e usa `media-record`;
   - notificação `recordingStarted` transitória (fecha em 4 s ou ao sair de Recording) com instrução de finalizar pelo ícone ou atalho global (detecta Meta+R ou atalho do modo);
   - em `Rendering`, atualiza tooltip e notificação `recordingSaveInProgress` ("Please wait"; clicar interrompe renderização e perde dados);
   - a cada segundo atualiza o subtítulo do ícone: "Time recorded: %1\nClick to finish recording".
10. **X11:** `VideoPlatformNull` com mensagem "Screen recording is not available on X11."; a aba Recording fica desabilitada com tooltip "This feature is not supported on the current platform".
11. **Atalhos durante gravação:** qualquer ativação (atalho global/CLI/D-Bus) chama `finishRecording()`; limitação conhecida.

**Player embutido (`RecordingView.qml`):**

- Para `.gif` e `.webp`: `AnimatedImage`, sem barra de seek; clique na imagem pausa/retoma.
- Para `.webm`/`.mp4`: `MediaPlayer` + `VideoOutput` + `AudioOutput`; barra flutuante aparece no hover com Play/Pause, slider de seek (desabilitado se não `seekable`) e tempo `posição / duração`; pausa ao carregar ou ao parar.
- Enquanto grava, mostra título "Recording:\n%1" com o tempo decorrido.
- Arrastar a imagem também arrasta a janela do viewer (quando não está editando).

### 1.10 OCR (Tesseract)

- **Engine:** `OcrManager` cria `OcrWorker` em `QThread` própria; usa a API C++ do Tesseract (`tessdata` via `TessBaseAPI::GetDatapath` / `TESSDATA_PREFIX`). O status é `Ready` | `Processing` | `Error`; "disponível" só após inicialização bem-sucedida. A inicialização é assíncrona na construção do singleton.
- **Idiomas:**
  - lista todos os `*.traineddata` em `tessdata`, exclui `osd`, ordena;
  - códigos especiais mapeados para nome de idioma (ex.: `deu_frak`/`deu_latf` → `de`, `ell` → `el`, `eng` → `en`, `epo` → `eo`, etc.) e exibidos via nomes localizados;
  - `MAX_OCR_LANGUAGES = 4`, `MIN_OCR_LANGUAGES = 1`;
  - se a configuração persistida (`ocrLanguages`, default `["eng"]`) não tiver nenhum idioma válido, usa o primeiro idioma disponível (não-`osd`) como fallback e **persiste** essa correção;
  - o seletor de Preferências desabilita checkboxes não marcados ao atingir 4; ao marcar um 5º, o último excedente é desmarcado; desmarcar o último selecionado restaura o padrão (`eng` se existir, senão o primeiro disponível); durante `Processing` os checkboxes ficam desabilitados; estado "modificado" alimenta o botão Apply do diálogo.
- **Reconhecimento:**
  - `recognizeText(image)`: usa os idiomas configurados; timeout de **30 s** (erro se estourar); estado `Processing`; ao terminar copia o texto para o clipboard (`QApplication::clipboard()->setText`), emite `textRecognized(texto, idiomasAtivos, sucesso)` e volta a `Ready`.
  - `recognizeTextWithLanguage(image, code)`: usa um idioma avulso (submenu "Extract Text by Language"), sem persistir; ao final restaura os idiomas configurados.
- **Fluxo na UI:**
  - botão "Extract Text" no toolbar do viewer/overlay (visível se OCR disponível; habilitado fora de vídeo e se não `Processing`) e no overlay, que aciona `startOcrExtraction()`; se há janelas de captura, aceita a seleção automaticamente (o `accepted` trata `m_ocrExportInProgress`: pula auto-save/copy image, marca `quitAfterOcr` se `closeAfterOcr`, e preserva a cópia do texto);
  - mensagens inline: "Extracting text from image..." (busy, delay 200 ms), "Text extraction completed" (some em 10 s), "No text found in the image", "Text extraction failed", "OCR is not available.", "No screenshot available.";
  - notificação `ocrTextExtracted`: título "Text Extracted", texto "Text copied to clipboard.\nLanguages used: …", ícone `document-scan`, ação "Open in Text Editor" que grava `spectacle_ocr_<timestamp>.txt` em `QDir::tempPath()` (timestamp `yyyyMMdd_HHmmss`) e abre com `KIO::OpenUrlJob` (startup id da notificação, apaga o temporário depois); notificação fica disponível no histórico por até 180 s (timer + `QEventLoopLocker`).
- **Menu Exportar:** submenu "Extract Text by Language" com um item por idioma disponível (exceto `osd`); desabilitado enquanto `Processing`; mensagens para engine ausente, inicializando, sem dados de idioma ou erro de init (orienta instalar Tesseract OCR).
- **Preferências → General → Text Recognition (OCR):** seletor com scroll; checkbox "Close after extraction (skips auto-save)" + tooltip; quando OCR indisponível, esconde seletor/checkbox e mostra "OCR functionality is not available" + tooltip de pacotes.
- **"Edit existing" + OCR:** funciona sobre a imagem carregada; `closeAfterOcr` só se aplica ao fluxo de OCR (não ao botão normal de salvar).

### 1.11 Interface completa

#### 1.11.1 Janela de Diálogo / Página inicial (`DialogPage.qml`, modo `ViewerWindow::Dialog`)

Mostrada quando o Spectacle inicia sem capturar (`launchonly`, `launchAction=DoNotTakeScreenshot`, ou pós-captura em alguns fluxos). Não tem barra de título própria além da janela; tamanho fixo ao conteúdo (largura/altura mínimas = implícitas).

- **Cabeçalho:** `Kirigami.NavigationTabBar` com duas abas:
  - **Screenshot** (ícone `camera-photo`; selecionada por padrão);
  - **Recording** (ícone `camera-video`; desabilitada se não houver modos de gravação; tooltip "This feature is not supported on the current platform").
- Aba **Screenshot** (grade 2×2 com fluxo TopToBottom):
  - título "Take a Screenshot:";
  - coluna de botões de modo (componente `CaptureModeButtonsColumn`, itens dinâmicos do `CaptureModeModel`; botão vira "Cancel (N seconds)" com barra de progresso durante o atraso);
  - título "Options";
  - coluna de configurações (`CaptureSettingsColumn`):
    - "Include mouse pointer" (tooltip "Show the mouse cursor in the screenshot image.");
    - "Include window titlebar and borders" (tooltip);
    - "Include window shadow" (tooltip; desabilitado se decorações desligadas);
    - "Quit after manual Save or Copy" (tooltip);
    - "Capture on click" (visível só se `Immediate | OnClick`; tooltip);
    - "Delay:" + `DelaySpinBox` (0 a 99 s; texto "No Delay" em 0; "%1 second(s)" ou decimal; validação com locale; suporta 2 casas decimais, passo de 1 s; desabilitado quando Capture on click marcado);
  - linha de botões: **"Configure Spectacle…"** (ícone `configure`, abre Preferências) e **"Help"** (ícone `help-contents`, abre menu Ajuda).
- Aba **Recording** (mesma grade):
  - título "Make a Recording:";
  - botões de modo (`RecordingModeButtonsColumn`): Rectangular Region, Full Screen, Window (conforme suportado);
  - título "Options";
  - configurações (`RecordingSettingsColumn`): "Include mouse pointer", "Record system audio", "Record microphone" (desabilitados com `Accessible.description` quando o formato não suporta áudio), aviso "The selected video format does not support audio.";
  - mesmos botões Configure/Help.
- Lista de mensagens inline no cabeçalho (ocupa a largura toda; animações de entrada/saída).
- Atalho `StandardKey.Preferences` (Ctrl+Shift+,) via `Shortcut` QML; arrastar a janela por qualquer área vazia via `DragHandler` + `startSystemMove()`.
- Título da janela: "Spectacle" (nome do app) salvo presets (ver 1.12).

#### 1.11.2 Janela de Visualização (`ViewerPage.qml`, modo `ViewerWindow::Viewer`)

- **Header/toolbar principal (`ButtonGrid`):**
  - Undo/Redo (só visíveis quando `annotating`; `autoRepeat`; habilitados por `undoStackDepth > 0` / `redoStackDepth > 0`);
  - Save (ícone, só se não vídeo);
  - Save As (ícone no modo imagem; texto+ícone no modo vídeo);
  - Copy (ícone, só não vídeo);
  - Extract Text (ícone, só não vídeo e OCR disponível);
  - Copy Location (visível só no modo vídeo);
  - Export (ícone `document-share`; só não vídeo);
  - Edit… (checkable, alterna `annotating`; só não vídeo);
  - separador;
  - New Screenshot (menu de modos de captura com atalhos globais);
  - New Recording (menu de modos de gravação; desabilitado sem suporte; tooltip);
  - Options (menu de configurações rápidas + Preferências + Ajuda).
- **Modo imagem, normal (não editando):** `ScreenshotView` mostra a imagem ajustada à janela (`fitZoom`), com zoom mín `min(fit,1)` e máx `max(min,8)`; arrastar a imagem move a janela do viewer (`startDrag()`); scroll do mouse rola; sem pan (só em anotação com ferramenta None). `AnnotationEditor` fica desabilitado.
- **Modo imagem, editando (`annotating`):**
  - barra lateral esquerda de anotações (`AnnotationsToolBarContents`, ícones, TopToBottom, com "None"): 13 ferramentas; Crop só no viewer; Select habilitado com histórico > 0; tooltips com dicas (Shift/Ctrl);
  - barra inferior de opções (`AnnotationOptionsToolBarContents`): Stroke, Fill, Strength, Font, Number, Shadow conforme a ferramenta/item selecionado; separador; label "Zoom:"; `SpinBox` de zoom de `minZoom×100` a `maxZoom×100`, passo 25, sufixo `%`; "Image Zoom" tooltip;
  - `ScreenshotView` em estado annotating: `Flickable` com pan pelas barras de rolagem, zoom por Ctrl+wheel/pinch, `AnnotationEditor` em escala 1:1 ou fit, `CropTool` quando ferramenta Crop; dica central do Crop aparece quando o CropTool não tem foco/está opaco;
  - atalhos: `StandardKey.Undo`, `StandardKey.Redo`, `ZoomIn`, `ZoomOut`, `Preferences`; Delete/Backspace no `AnnotationViewport`.
- **Modo vídeo:** `RecordingView` (ver 1.9); toolbar sem Undo/Redo/Copy/Edit/OCR/Export; Save desabilitado; Save As com rótulo; Copy Location visível; menus New Screenshot/New Recording/Options presentes.
- **Mensagens inline** no topo (abaixo do header; sobrepõem-se à direita da barra de anotações).
- **Tamanho:** mínimo = max(largura do header, largura da barra de anotações + separador + footer, 480 px) por altura do header + max(barra de anotações, footer); tamanho da janela restaurado de `[ViewerWindow]` no `spectaclerc` e salvo ao esconder/fechar.
- **Fundo:** papel `QPalette::Base` no viewer; `QPalette::Window` no diálogo; acompanha mudança de paleta do sistema.
- **Títulos:** `Unsaved*` ao capturar; nome do arquivo salvo; `arquivo*` (preset Modified, disponível no código); "N seconds" durante countdown; "Previous" restaura título anterior ao cancelar; padrão = nome do app.

#### 1.11.3 Barra de menus/controles do overlay e do viewer

- **Options menu** (`OptionsMenu.cpp`):
  - seção "Screenshot Settings": Include mouse pointer, Include window titlebar and borders, Include window shadow, Quit after manual Save or Copy; separador; Capture On Click (se suportado); "Delay:" + SmartSpinBox (0–999 s, 1 casa decimal, passo 1, "No Delay"; desabilitado com On Click);
  - seção "Recording Settings": Include mouse pointer, Record system audio, Record microphone;
  - separador; Preferences… (abre Preferências); submenu Help. Itens checkable mantêm o menu aberto ao clicar/teclar Enter/Espaço.
- **Screenshot Modes menu:** um item por modo do `CaptureModeModel` com os atalhos globais atuais; clicar chama `takeNewScreenshot(mode)` e salva `captureMode`.
- **Recording Modes menu:** um item por modo do `RecordingModeModel` com atalhos globais; clicar chama `startRecording(mode)` (com `videoIncludePointer`).
- **Export menu:**
  - "Open Default Screenshots Folder" (abre `imageSaveLocation` via KIO);
  - "Print" (diálogo de impressão; se aberto a partir do overlay, aceita a seleção antes);
  - "Extract Text by Language" (submenu de OCR; ver 1.10);
  - "Share" (submenu KDE Purpose, somente se compilado com KF6Purpose; usa `tempSave()`, MIME type, URLs; mostra erro inline se falhar);
  - separador; aplicativos instalados que tratam `image/png` (via KApplicationTrader, com ícone e nome; salvam antes de abrir se necessário); separador; "Other Application…" (`KStandardShortcut::open`, seletor de aplicativo do KIO).
- **Help menu:** itens padrão do `KHelpMenu`: Handbook, What's This?, Report Bug…, Switch Application Language…, About Spectacle…, About KDE… (diálogos com parent transiente correto; abrem acima de janela fullscreen).
- **Menus:** todos são `QMenu` com fundo translúcido, ancorados em botões QML via `SpectacleMenu::popup` (posicionamento Wayland via propriedades `_q_waylandPopupAnchor/AnchorRect/Gravity/ConstraintAdjustment`; X11 calcula ponto e reposiciona se estourar a tela; fecha ao clicar fora).

#### 1.11.4 Preferências (`SettingsDialog`, KConfigDialog em modo lista)

- **Páginas:** General (ícone `spectacle`), Image Saving (`image-x-generic`), Video Saving (`video-x-generic`), Shortcuts (`preferences-desktop-keyboard`).
- Botões padrão do KConfigDialog: OK, Cancel, Apply, Reset, Help (habilitados conforme `hasChanged`/`isDefault`; inclui alterações de OCR e atalhos).
- **General:**
  - "When launching Spectacle:" combo `launchAction`: Take rectangular screenshot (padrão), Take full screen screenshot, Use last-used capture mode, Do not take a screenshot automatically;
  - "After taking a screenshot:" checkbox `autoSaveImage` "Save file to default folder"; combo `clipboardGroup`: Do not copy anything (padrão), Copy image to clipboard, Copy file location to clipboard;
  - "While Spectacle is running" → "Press screenshot key to:" combo `printKeyRunningAction`: Take a new Screenshot (padrão), Open a new Spectacle window, Return focus to Spectacle (removido em Wayland);
  - "Rectangular Region Selection": "General:" checkbox `useLightMaskColor` "Use light background"; checkbox `useReleaseToCapture` "Accept on click-and-release"; "Show magnifier:" combo (Never, Always, While holding Shift — padrão); "Remember selected area:" combo (Never, Always, Until Spectacle is closed — padrão);
  - "Text Recognition (OCR)": "Languages for OCR:" seletor com scroll de checkboxes; "Text extraction:" + checkbox `closeAfterOcr` "Close after extraction (skips auto-save)" + ícone de ajuda com tooltip; quando indisponível, mensagem e tooltip de pacotes.
- **Image Saving:**
  - "Save Location:" `KUrlRequester` (`imageSaveLocation`);
  - "Compression Quality:" slider 0–100 + spinbox `%` + texto "For lossy image formats like JPEG"; desabilitado para formatos sem perda/sem suporte a qualidade;
  - "Filename:" `QLineEdit` (`imageFilenameTemplate`) + combo de formato preferido (PNG, JPEG, WebP, AVIF, JXL com descrições e habilitação por handler);
  - `Preview` do nome gerado; tabela de placeholders clicáveis (insere no template; "Show More"/"Show Fewer"; inclui barra `/` para subpasta);
  - ao digitar extensão reconhecida no fim do template, remove a extensão do template e troca o combo de formato para o correspondente.
- **Video Saving:**
  - "Save Location:" `KUrlRequester` (`videoSaveLocation`);
  - combo de formato de vídeo (`VideoFormatComboBox` sobre `VideoFormatModel`);
  - "Filename:" `QLineEdit` (`videoFilenameTemplate`) com auto-seleção de formato ao digitar extensão;
  - preview do nome + tabela de placeholders clicáveis (mesma lógica; sem qualidade de vídeo).
- **Shortcuts:** editor `KShortcutsEditor` (tipo GlobalAction) com as 10 ações do `ShortcutActions`; mostra atalhos padrão/atuais, permite alterar, "Default" restaura; salva via `KShortcutsEditor::save()`.
- **Comportamento:** diálogo fica `WindowStaysOnTopHint` se a janela pai estiver; suspende sincronização de OCR enquanto edita e retoma ao fechar; `OcrLanguageSelector` recarrega ao abrir.

#### 1.11.5 Outras janelas/diálogos

- **Menu de contexto de texto** para campos (zoom, stroke width, número, Delay, templates etc.): copiar, colar, selecionar tudo etc. conforme `TextContextMenu.cpp`.
- **Diálogos nativos/previstos:** `KMessageBox::error` (erros em modo Gui/DBus; em background imprime aviso), `QFileDialog` (Salvar como de imagem/vídeo, com filtros MIME), `QPrintDialog`, `QColorDialog`, `QFontDialog`, `KAboutApplicationDialog`, `KBugReport`, `KSwitchLanguageDialog`, `KAboutKdeDialog`, seleção de aplicativo KIO.
- **Janela de captura:** sem decorações, fullscreen, transparente para input durante gravação; sincroniza visibilidade/título entre todas as instâncias; `xdg_toplevel` tag `region-editor`.
- **Acessibilidade:** botões com `Accessible.role: Accessible.ButtonMenu` nos botões de menu; `Accessible.description` nos checkboxes de áudio desabilitados; `focusPolicy` forte em toolbars; foco visível; navegação por teclado; `LayoutMirroring` para RTL em DialogPage, ViewerPage, overlay e barras.

### 1.12 Integrações de sistema

#### D-Bus (`org.kde.Spectacle`, objeto `/`, sessão)

Métodos (XML; os argumentos `int` aceitam `-1` = usar configuração, `0` = não, `1` = sim):

| Método | Argumentos | Ação |
|---|---|---|
| `StartAgent` | — | Presente no XML ("Starts Spectacle and shows the GUI"), **sem slot correspondente no adaptador** no snapshot; decisão necessária (implementar como abrir GUI ou manter inerte) |
| `FullScreen` | `includeMousePointer` | Captura todas as telas |
| `CurrentScreen` | `includeMousePointer` | Captura monitor atual |
| `ActiveWindow` | `includeWindowDecorations`, `includeMousePointer`, `includeWindowShadow` | Captura janela ativa |
| `WindowUnderCursor` | `includeWindowDecorations`, `includeMousePointer`, `includeWindowShadow` | Captura janela sob cursor |
| `RectangularRegion` | `includeMousePointer` | Captura região (sem decorações/sombra: `false`) |
| `RecordRegion` | `includeMousePointer` | Inicia gravação de região |
| `RecordScreen` | `includeMousePointer` | Inicia gravação de tela |
| `RecordWindow` | `includeMousePointer` | Inicia gravação de janela |
| `OpenWithoutScreenshot` | — | Abre GUI sem capturar |

Sinais: `ScreenshotTaken(fileName)`, `ScreenshotFailed(message)`, `RecordingTaken(fileName)`, `RecordingFailed(message)`. Todos os métodos são `Q_NOREPLY` (sem retorno). O `Main.cpp` também registra `SpectacleCore` no barramento em `/` (propriedades/sinais internos) e o serviço `org.kde.Spectacle`.

#### Atalhos globais (`ShortcutActions` / `KGlobalAccel`, componente `org.kde.spectacle.desktop`)

| Nome interno | Rótulo | Padrão |
|---|---|---|
| `_launch` | Launch Spectacle | `Print`, `Meta+Shift+S` |
| `FullScreenScreenShot` | Capture Entire Desktop | `Shift+Print` |
| `CurrentMonitorScreenShot` | Capture Current Monitor | — |
| `ActiveWindowScreenShot` | Capture Active Window | `Meta+Print` |
| `RectangularRegionScreenShot` | Capture Rectangular Region | `Meta+Shift+Print` |
| `WindowUnderCursorScreenShot` | Capture Selected Window (Wayland) / Capture Window Under Cursor (X11) | `Meta+Ctrl+Print` |
| `RecordScreen` | Start/Stop Screen Recording | `Meta+Alt+R` |
| `RecordWindow` | Start/Stop Window Recording | `Meta+Ctrl+R` |
| `RecordRegion` | Start/Stop Region Recording | `Meta+Shift+R`, `Meta+R` |
| `OpenWithoutScreenshot` | Launch Spectacle without capturing | — |

Os `objectName` coincidem com as ações do `.desktop`. O componente no KGlobalAccel é `desktopFileName + ".desktop"` (normalmente `org.kde.spectacle.desktop`). Os 9 primeiros nomes (exceto `_launch`? todos os 9 de captura/abertura) aparecem como `Desktop Action` no `.desktop` com `Exec` correspondente:

`FullScreenScreenShot` → `-f`; `CurrentMonitorScreenShot` → `-m`; `ActiveWindowScreenShot` → `-a`; `RectangularRegionScreenShot` → `-r`; `WindowUnderCursorScreenShot` → `-u`; `RecordRegion` → `-R region`; `RecordScreen` → `-R screen`; `RecordWindow` → `-R window`; `OpenWithoutScreenshot` → `-l`.

#### Notificações (`spectacle.notifyrc`, 5 eventos)

| Evento | Título | Comentário | Ação |
|---|---|---|---|
| `newScreenshotSaved` | New Screenshot Saved | A new screenshot was captured and saved | Popup |
| `recordingStarted` | Recording Started | A recording was started | Popup |
| `recordingSaveInProgress` | Saving Recording | A recording is being saved | Popup |
| `recordingSaved` | Recording Saved | A recording was captured and saved | Popup |
| `ocrTextExtracted` | Text Extracted | Text has been extracted from image using OCR | Popup |

#### Bandeja e launcher

- **Bandeja:** só durante gravação (`KStatusNotifierItem` via SNI/StatusNotifierWatcher do Plasma); ícone animado WebP; clique finaliza; fallback `media-record` com aviso se não houver suporte a WebP animado.
- **Unity Launcher:** sinal D-Bus `com.canonical.Unity.LauncherEntry.Update` (`progress-visible`, `progress`) durante atraso de captura; reset no construtor.
- **Single instance:** `KDBusService::Unique`; segunda execução encaminha `activate(arguments, workingDirectory)` e `activateAction(actionName, parameter)`; `--new-instance` contorna.
- **Sessão:** desabilita restauração pelo gerenciador de sessão (`RestartNever` em `commitDataRequest`/`saveStateRequest`).
- **Arquivo recente:** `KRecentDocument::add(url, desktopFileName)` ao salvar imagem local/remota.
- **Ativação:** token `XDG_ACTIVATION_TOKEN` lido no início e reaplicado a cada janela ao mostrar (Wayland).

### 1.13 Configuração, persistência e migrações

Arquivo: `spectaclerc` (KSharedConfig; tipicamente `~/.config/spectaclerc`), com grupos e chaves definidos em `spectacle.kcfg`:

| Grupo | Chave | Tipo | Default / observação |
|---|---|---|---|
| General | `launchAction` | Enum | `TakeRectangularScreenshot`; opções: TakeRectangularScreenshot, TakeFullscreenScreenshot, UseLastUsedCapturemode, DoNotTakeScreenshot |
| General | `printKeyRunningAction` | Enum | `TakeNewScreenshot`; TakeNewScreenshot, StartNewInstance, FocusWindow |
| General | `autoSaveImage` | Bool | `false` |
| General | `closeAfterOcr` | Bool | `false` ("Close after extraction (skips auto-save)") |
| General | `clipboardGroup` | Enum | `PostScreenshotDoNothing`; PostScreenshotDoNothing, PostScreenshotCopyImage, PostScreenshotCopyLocation |
| General | `useLightMaskColor` | Bool | `false` |
| General | `showMagnifier` | Enum | `ShowMagnifierShiftHeld`; ShowMagnifierNever, ShowMagnifierAlways, ShowMagnifierShiftHeld |
| General | `useReleaseToCapture` | Bool | `false` |
| General | `rememberSelectionRect` | Enum | `UntilClosed`; Never, Always, UntilClosed |
| General | `ocrLanguages` | StringList | `["eng"]` (1–4 códigos Tesseract) |
| GuiConfig | `selectionRect` | RectF | `0,0,0,0` (última região se Remember=Always) |
| GuiConfig | `captureOnClick` | Bool | `false` |
| GuiConfig | `includePointer` | Bool | `false` |
| GuiConfig | `videoIncludePointer` | Bool | `true` |
| GuiConfig | `videoRecordSystemAudio` | Bool | `false` |
| GuiConfig | `videoRecordMicrophone` | Bool | `false` |
| GuiConfig | `includeDecorations` | Bool | `true` |
| GuiConfig | `includeShadow` | Bool | `true` |
| GuiConfig | `quitAfterSaveCopyExport` | Bool | `false` |
| GuiConfig | `captureDelay` | Double | `0` (segundos; UI converte para ms) |
| GuiConfig | `captureMode` | Enum | `AllScreens` (CaptureModeModel::CaptureMode; usado por UseLastUsedCapturemode e ao trocar de modo) |
| ImageSave | `imageSaveLocation` | Url | `<Pictures>/Screenshots/` (nome da pasta traduzido uma vez e persistido em `translatedScreenshotsFolder` no mesmo grupo) |
| ImageSave | `imageCompressionQuality` | UInt | `90` (0–100) |
| ImageSave | `preferredImageFormat` | String | `png` |
| ImageSave | `imageFilenameTemplate` | String | `i18n("Screenshot") + "_<yyyy><MM><dd>_<HH><mm><ss>"` |
| ImageSave | `lastImageSaveLocation` | Url | `imageSaveLocation()` |
| ImageSave | `lastImageSaveAsLocation` | Url | `imageSaveLocation()` |
| VideoSave | `videoSaveLocation` | Url | `<Movies>/Screencasts/` (pasta traduzida uma vez em `translatedScreencastsFolder`) |
| VideoSave | `preferredVideoFormat` | Enum | `DefaultFormat` (= `WebM_VP9`) |
| VideoSave | `videoFilenameTemplate` | String | `i18n("Screencast") + "_<yyyy><MM><dd>_<HH><mm><ss>"` |
| VideoSave | `lastVideoSaveLocation` | Url | `videoSaveLocation()` |
| VideoSave | `lastVideoSaveAsLocation` | Url | `videoSaveLocation()` |
| ViewerWindow | tamanho da janela | KWindowConfig | restaurado/salvo pelo `ViewerWindow` (não está no `kcfg`) |

- **Migrações `kconf_update`:** `24.02.0-video_format` (remove opções antigas de vídeo; separa salvar imagem/vídeo), `24.02.0-keep_old_save_location` (mantém locals antigos), `24.02.0-rename_settings` (renomeia chaves), `24.02.0-keep_old_filename_templates`, `24.05.2-change_placeholder_format` (troca `%` por `<token>`). O `spectaclerc` guarda metadados `update_info` do kconf_update.
- **Preferências da KQuickImageEditor:** ficam no **mesmo `spectaclerc`**, no grupo `[Annotations]` (verificado no arquivo real do Spectacle 6.8.4 em `fixtures/baseline/user-spectaclerc-keys.txt`), geradas por `annotationconfig.kcfg`: persistem por ferramenta o tipo ativo, larguras (freehand 4, highlighter 20, line 4, arrow 4, rectangle 2, ellipse 2), cores de contorno (freehand/line/arrow vermelho; highlighter amarelo; rectangle/ellipse preto), preenchimentos (rectangle/ellipse/number vermelho), forças (blur/pixelate 0,25), fontes (text/number), cores de fonte (text/number preto), sombras (freehand/line/arrow/rectangle/ellipse/text/number = true). Precisa ser preservado (ou migrado) para não perder preferências do usuário.
- **Variáveis de ambiente:** `SPECTACLE_IMAGE_PLATFORM`, `SPECTACLE_VIDEO_PLATFORM` (apenas teste; valores = nomes de classe C++), `XDG_ACTIVATION_TOKEN`, `TESSDATA_PREFIX`/datapath do Tesseract, `KWIN_SCREENSHOT_NO_PERMISSION_CHECKS` (nota do README para builds próprios).
- **Escrita atômica:** `KConfig`/KSharedConfig; no Rust, preservar escrita atômica, não descartar chaves desconhecidas (de outras versões/plugins) e manter compatibilidade bidirecional (v1 C++ lê o que Rust escreveu e vice-versa).

### 1.14 Internacionalização e acessibilidade

- **Idiomas:** 58 catálogos `.po` (incluindo `pt_BR`), domínio de tradução `spectacle`; `.desktop` traduz Name, GenericName, Comment, Keywords e os nomes das 9 ações; AppStream traduzido. QML usa `i18n()`, `i18nc()`, `i18np()`, `i18ncp()`, `xi18nc()` via `KLocalizedQmlContext`. C++ usa `i18n`/`xi18nc`/`ki18nc` do KF6I18n.
- **Textos:** o snapshot tem dezenas de strings contextuais (ex.: títulos "Screenshot"/"Recording", ações, tooltips, mensagens de erro, rótulos de formato). A tradução não é "extra opcional": faz parte da paridade.
- **Acessibilidade:** `Accessible.role`, `Accessible.description`, foco forte, atalhos de teclado, `LayoutMirroring` para RTL, `Kirigami.Heading`, contraste pelo tema KDE, `text-wrap: balance`? (QML usa elide/wrap); `QQuickWindow::NativeTextRendering`; tamanhos de fonte do sistema.
- **Tema:** paleta do sistema (Breeze claro/escuro automático), Kirigami Units/ícones do tema; sem cores hardcoded além de preto/branco da máscara e ícones.

### 1.15 Baseline de testes atual e lacunas

- Único teste: `FilenameTest` (QTest guiless) com 6 funções: strings, tokens de data, título de janela, numeração sequencial, combinação. Cobre apenas `ExportManager::formattedFilename`.
- **Não há** testes de: overlay/seleção, captura KWin/XCB, gravação, OCR, exportação real, clipboard, D-Bus, CLI, configuração, UI, acessibilidade ou traduções.
- Logo, a primeira tarefa de qualidade é criar **testes de caracterização** contra o binário C++ (instalado 6.8.4 e/ou build do snapshot 6.8.80) antes de portar cada área.

### 1.16 Limitações e peculiaridades do snapshot (para não copiar bugs sem querer)

1. **Wayland depende de KWin:** não funciona em outros compositores Wayland; não há fallback via xdg-desktop-portal.
2. **Gravação só em Wayland/KWin:** X11 não grava; não há suporte a PipeWire em X11.
3. **KWin ScreenShot3 vs ambiente local:** o KWin 6.8.4 local só tem ScreenShot2; testar captura exige build com ScreenShot3 ou fallback implementado.
4. **On-click no KWin:** não suportado; cai para captura imediata.
5. **Ativar durante gravação finaliza a gravação** e ignora a nova captura.
6. **Focar janela existente no Wayland** não é possível de forma programática; a opção é removida da UI.
7. **Sombra no XCB** é uma aproximação via `QGraphicsDropShadowEffect` (20 px blur, margem 40 px), diferente da sombra do KWin.
8. **Arquivos QML não instanciados** no snapshot: `ShortcutsTextBox.qml`, `CaptureOptions.qml`, `RecordOptions.qml`, `NewScreenshotToolButton.qml`, `HelpMenuButton.qml`. Estão listados no CMake, mas não são usados pelas telas ativas; decisão explícita: não recriar (ou manter apenas como recursos se algum teste externo depender deles).
9. **`StartAgent`** está no XML D-Bus, mas não há slot no adaptador; manter compatibilidade ou implementar como equivalente a `OpenWithoutScreenshot` (decisão registrada em ADR).
10. **KIO e KDE Purpose:** salvamento remoto, "abrir com", "pasta padrão", "compartilhar" e notificações dependem de KIO/KService/Purpose; um port nativo precisará de estratégia específica (Trilha B).
11. **DPI fracionário e múltiplos monitores:** a combinação de imagens e o overlay usam aritmética própria (Geometry + subGeometryList); qualquer simplificação gera regressão visual.
12. **Dependência de plugins de imagem do sistema:** formatos disponíveis variam conforme `qtimageformats`/`kimageformats`; o combo de formato e o "Salvar como" refletem o que está instalado.

---

## 2. Estratégia de migração

### 2.1 O que significa “não perder nenhum elemento”

A paridade será medida em cinco contratos, todos rastreados na `MATRIZ-PARIDADE.md`:

1. **Contrato de UI:** cada tela, barra, botão, menu, diálogo, campo, checkbox, combo, slider, tooltip, estado vazio/erro/loading, texto e atalho de teclado continua existindo, com a mesma função e textos equivalentes (traduzidos).
2. **Contrato de comportamento:** cada fluxo (captura, seleção, anotação, exportação, gravação, OCR, cancelamento, erro, retorno ao viewer, saída) produz os mesmos efeitos observáveis (imagem, arquivo, clipboard, configuração, notificação, sinal D-Bus).
3. **Contrato de dados:** arquivos gerados (imagens, vídeos, nomes, `spectaclerc`, estado de gravações temporárias) e configurações são compatíveis e reversíveis com a versão C++.
4. **Contrato de sistema:** CLI, D-Bus, atalhos globais, desktop actions, single-instance, bandeja, notificações e integração KDE continuam funcionando.
5. **Contrato de idioma/acessibilidade:** os 58 catálogos continuam carregando; `pt_BR` e `en` são verificados em snapshots; foco, teclado, RTL e leitores de tela (AccessKit/Accessibility do Qt) preservados.

**Regra de ouro:** um item só vira “verde” quando tem (a) implementação, (b) teste automatizado correspondente e (c) evidência (saída de teste, screenshot ou fixture). Sem teste, não fecha.

### 2.2 Trilhas de migração

```mermaid
flowchart LR
  subgraph A["Trilha A — recomendada (Rust-first com QML preservado)"]
    A0["F0 Baseline + spikes"] --> A1["F1 Domínio + Config (Rust)"]
    A1 --> A2["F2 Captura (Rust)"]
    A1 --> A3["F3 Casca QML via CXX-Qt"]
    A2 --> A4["F4 Export (Rust)"]
    A3 --> A4
    A2 --> A5["F5 Gravação (Rust + PipeWire)"]
    A4 --> A6["F6 OCR + Anotação"]
    A5 --> A6
    A6 --> A7["F7 Integrações KDE + i18n"]
    A7 --> A8["F8 Paridade + cutover v1.0"]
  end

  A8 --> G{"Binário 100% Rust é obrigatório?"}
  G -->|Não| FIM["Fim: Rust na lógica, QML/Kirigami na UI"]
  G -->|Sim| B["Trilha B — F9–F12: UI nativa Rust + porte do KQuickImageEditor"]
  B --> BEND["Fim: zero Qt/KF6/KQuickImageEditor"]
```

#### Trilha A — Rust-first com QML preservado via CXX-Qt (recomendada)

**O que muda:**

- `SpectacleCore`, `ImagePlatform*`, `VideoPlatform*`, `ExportManager`, `OcrManager`, `SelectionEditor`, modelos, menus (lógica), configuração, CLI, D-Bus, atalhos e notificações passam a ser **crates Rust**.
- O QML (46 arquivos) e os 3 formulários `.ui` permanecem como **apresentação**, carregados pelo runtime Qt existente. As ligações que hoje apontam para singletons C++ (`SpectacleCore`, `Settings`, `Geometry`, `SelectionEditor`, `CaptureModeModel`, `InlineMessageModel`, etc.) passam a apontar para objetos Rust registrados via CXX-Qt (ou propriedades de contexto quando um recurso de registro não existir).
- `qt-shim/` contém adaptadores C++ **sem regra de negócio** para tipos externos que não têm equivalente Rust: `AnnotationDocument`/KQuickImageEditor, `KIO`, `KGlobalAccel`, `KNotification`, `KStatusNotifierItem`? (pode ser Rust com `ksni`), `QPrintDialog`/`QPrinter`, `QFileDialog`, `QColorDialog`/`QFontDialog`, `KHelpMenu`, `KShortcutsEditor`, `Purpose::Menu`, `KRecentDocument`. Meta: **≤ 1.500 linhas C++**, todas revisadas e listadas.
- `KQuickImageEditor 0.7` permanece como biblioteca C++ externa (já é compartilhada por outros apps KDE). A lógica de orquestração da anotação (quando sincronizar, quando recortar, fluxo de OCR, commit) fica em Rust.

**Por que é a recomendada:**

- É a única opção que garante **interface idêntica** (Kirigami/Breeze, QML, DPI fracionário, RTL, traduções, acessibilidade, animações) sem reescrever 4,3 mil linhas de QML e 11,3 mil linhas de KQuickImageEditor de uma vez.
- O risco fica concentrado em peças testáveis de forma isolada (captura, exportação, gravação, OCR, config).
- Permite migrar incrementalmente com o app sempre utilizável, e a versão C++ vira oráculo de paridade.
- O trabalho de plataforma (D-Bus, PipeWire, XCB, templates, config) é 100% aproveitado na Trilha B, se ela for necessária.

**O que não é:** não é “zero Qt”. O binário ainda linka Qt 6, KF6 e KQuickImageEditor. Isso está declarado desde já para não haver expectativa errada.

#### Trilha B — 100% Rust sem Qt/KF6/KQuickImageEditor (opcional/posterior)

Gatilho: requisito explícito de binário sem bibliotecas Qt/KDE C++. Só começa **depois** da paridade da Trilha A (F8), para que o oráculo comportamental esteja congelado e testado. Escopo:

- **F9 — Spike de UI nativa (2–3 semanas):** comparar **GPUI Kit 1.1.0** (já conhecido pela equipe), **Slint** e **Iced** em: overlay transparente fullscreen por monitor em Wayland (wlr-layer-shell via `layer-shell-rs`/`smithay-client-toolkit`), input regions, DPR fracionário, IME/texto, drag-and-drop, bandeja, diálogos, tema Breeze, acessibilidade (AccessKit), maturidade e licença. Escolher por ADR com prova de conceito do overlay (o maior risco).
- **F10 — Motor de anotação Rust (4–6 semanas):** portar de KQuickImageEditor só o subconjunto usado pelo Spectacle: `AnnotationDocument`, histórico, traços, 13 ferramentas, opções, crop, seleção com 8 alças, texto inline, blur/pixelate, renderização para RGBA e exportação; comparar imagens renderizadas pixel a pixel com o oráculo C++ (tolerância definida para blur/antialias).
- **F11 — UI nativa Rust (5–7 semanas):** reconstruir DialogPage, CaptureOverlay, ViewerPage, RecordingView, barras, menus, Preferências, diálogos, i18n e acessibilidade usando o contrato de UI da matriz; screenshots de regressão contra a casca QML; remover CXX-Qt/Qt/KF6/KQuickImageEditor; substituir KIO (GIO/GVfs + portal), KGlobalAccel (D-Bus KGlobalAccel + portal GlobalShortcuts), KNotification (D-Bus), Klipper hints (MIME types), impressão (portal/GTK print), Purpose (compartilhamento via portal).
- **F12 — Auditoria, empacotamento e cutover:** `ldd` sem Qt/KF6/KQuickImageEditor, matriz 100% verde na UI nativa, release e rollback.

Riscos e mitigação da Trilha B estão na seção 10.

### 2.3 Decisões arquiteturais (ADRs a registrar no início da F0)

| ADR | Decisão | Justificativa |
|---|---|---|
| 0001 | **Rust-first com casca QML via CXX-Qt** (Trilha A); UI nativa Rust só na Trilha B | Preserva interface e viabiliza migração incremental |
| 0002 | **CXX-Qt + `qt-shim/` mínimo** para tipos externos; proibir regra de negócio em C++ | Garante que a lógica migre de fato; shims são finos e inventariados |
| 0003 | **KQuickImageEditor 0.7 permanece externo na Trilha A**; porte só na Trilha B | 11,3 mil linhas; biblioteca já usada por outros apps KDE; risco/benefício |
| 0004 | **Backend KWin com ScreenShot3 e fallback ScreenShot2** | Snapshot exige ScreenShot3; KWin 6.8.4 local só tem ScreenShot2; fallback amplia compatibilidade |
| 0005 | **X11 via `x11rb` puro em Rust** (sem C++ XCB) | Mantém o backend X11 dentro do workspace Rust |
| 0006 | **Gravação:** captura via `wayland-client` + protocolo `zkde_screencast_unstable_v1` + `pipewire-rs`; codificação via GStreamer-rs (ou FFmpeg, decidido no spike F0) | KPipeWire não tem equivalente Rust direto; precisa de encoders VP9/H.264/WebP/GIF e áudio |
| 0007 | **Configuração compatível com `spectaclerc`**, escritas atômicas, chaves desconhecidas preservadas; migrações kconf_update reproduzidas em Rust | Rollback bidirecional e não perder preferências |
| 0008 | **Sem banco de dados**; estado em memória + temp dir + config | Mantém o modelo atual e a compatibilidade |
| 0009 | **i18n via KI18n no domínio QML/casca e mensagens estruturadas no Rust** (ID + argumentos) | Reaproveita os 58 `.po` existentes sem duplicar catálogos |
| 0010 | **Segurança de memória:** `#![forbid(unsafe_code)]` nos crates próprios; `unsafe` só em FFI isolado e revisado | Reduz risco de regressão em código novo |
| 0011 | **Tokio + thread Qt:** runtime Tokio multi-thread; resultados sempre entregues na thread da UI via `QMetaObject::invokeMethod`/canal | Não bloquear o event loop do Qt |
| 0012 | **Compatibilidade CLI:** manter as 23 opções do snapshot + aceitar `-t/--transientonly` como alias depreciado por uma versão | Scripts existentes (6.8.4) não quebram |
| 0013 | **`StartAgent` D-Bus:** implementar como abertura da GUI sem captura (equivalente a `OpenWithoutScreenshot`) ou manter inerte com teste explícito | XML já anuncia o método; decisão evita divergência silenciosa |

### 2.4 Alternativas descartadas

- **Big-bang “tudo em Rust de uma vez”, incluindo UI nativa (GPUI/Slint/Iced) e anotador:** maior risco de perder elementos de UI e integrações KDE; impossível validar paridade cedo; 12–18 meses com alto risco de cancelamento. Preferimos entregar a Trilha A primeiro.
- **Manter C++ e só “envolver” com Rust:** não migra nada; descartado.
- **Portar KQuickImageEditor inteiro para Rust antes do resto:** atrasa a entrega de valor e não é necessário para a paridade da Trilha A; fica para a Trilha B.
- **Usar xdg-desktop-portal como backend principal de captura:** não preserva os fluxos atuais (KWin oferece janela/workspace/região com opções que o portal não expõe igualmente); pode ser um backend extra futuro, fora do escopo de paridade.
- **Depender de `QImageWriter` para codificar imagens na Trilha A:** codificação é lógica de domínio; vai para Rust (`image` + codecs). A lista de formatos suportados no “Salvar como” continua sendo consultada ao Qt/KDE para refletir os plugins instalados.
---

## 3. Arquitetura alvo (Trilha A)

### 3.1 Workspace Rust

```text
spectacle-rs/
├── Cargo.toml                      # workspace (resolver = 2, edition 2024, rust-version fixada na F0)
├── Cargo.lock                      # versionado
├── rust-toolchain.toml             # canal fixo + rustfmt + clippy
├── crates/
│   ├── spectacle-domain/           # tipos, enums, geometria, filename engine, erros (puro)
│   ├── spectacle-config/           # schema, defaults, leitura/escrita compatível com spectaclerc, migrações
│   ├── spectacle-capture/          # porta CaptureBackend + orquestração de captura (sem Qt)
│   ├── spectacle-capture-kwin/     # ScreenShot3 (+ fallback ScreenShot2) via zbus
│   ├── spectacle-capture-xcb/      # X11 via x11rb (XFixes, RandR, EWMH, grab de ponteiro)
│   ├── spectacle-export/           # encode, temp workspace, nomes, auto-incremento, salvamento atômico, vídeo
│   ├── spectacle-qr/               # leitura de QR (texto/binário)
│   ├── spectacle-record/           # porta RecordBackend + máquina de estados de gravação
│   ├── spectacle-record-kwin/      # queryWindowInfo + zkde_screencast_unstable_v1 + PipeWire + encoder
│   ├── spectacle-ocr/              # worker Tesseract, idiomas, timeout, fallback
│   ├── spectacle-app/              # caso de uso/ator: estado, comandos, eventos, janelas, automações
│   ├── spectacle-ipc/              # CLI (clap) + D-Bus org.kde.Spectacle (zbus) + instância única
│   ├── spectacle-system/           # KGlobalAccel, bandeja (ksni), notificações, launcher, recentes
│   ├── spectacle-qt/               # ponte CXX-Qt: QObjects, modelos e singletons QML
│   └── spectacle-testkit/          # fakes, fixtures, relógio determinístico, geradores de imagem
├── qt-shim/                        # C++ mínimo (sem regra de negócio; ver 3.4)
├── qml/                            # 46 arquivos QML preservados (5 dormentes: decisão explícita)
├── ui/                             # 3 formulários .ui preservados
├── locales/                        # 58 .po preservados + strings novas
├── tests/
│   ├── fixtures/                   # spectaclerc, imagens, metadados, snapshots de CLI/D-Bus
│   ├── parity/                     # cenários dual-run C++ x Rust
│   └── ui/                         # screenshots e contratos de UI
├── docs/
│   ├── PLANO-MIGRACAO-RUST.md      # este documento
│   ├── MATRIZ-PARIDADE.md          # checklist vivo
│   └── adr/                        # ADRs 0001..0013
├── packaging/                      # PKGBUILD, .desktop, DBus service, notifyrc, CMake/CPack/Flatpak
└── .github/workflows/              # ci.yml, ui.yml, release.yml
```

**Regra de dependência:**

```mermaid
flowchart BT
  DOM["spectacle-domain
(puro: sem IO, sem async, sem Qt)"]
  APP["spectacle-app
(casos de uso, ator, portas)"]
  ADP["adapters
config, capture-kwin, capture-xcb, export, qr,
record-kwin, ocr, system"]
  IPC["spectacle-ipc
CLI + zbus"]
  QT["spectacle-qt
CXX-Qt QObjects + QML"]
  SHIM["qt-shim (C++)
KQuickImageEditor, KIO, QMenu, diálogos"]
  BIN["binário spectacle"]

  DOM --> APP
  APP --> ADP
  APP --> IPC
  APP --> QT
  ADP --> QT
  QT --> SHIM
  QT --> BIN
  IPC --> BIN
  ADP --> BIN
```

- `spectacle-domain`, `spectacle-config`, `spectacle-export`, `spectacle-app`, `spectacle-ocr` **não dependem de Qt, QML nem CXX-Qt**.
- Os adapters de plataforma dependem de crates de sistema, nunca de QML.
- Só `spectacle-qt` e `qt-shim` conhecem Qt/Kirigami/KQuickImageEditor. Isso mantém a porta aberta para a Trilha B trocar apenas essa camada.

**Crates de apoio previstos** (versões exatas fixadas no `Cargo.lock` na F0; não inventar números agora):

| Área | Crates candidatos | Observação |
|---|---|---|
| Async/ator | `tokio`, `tokio-util` (`CancellationToken`), `futures` | Runtime multi-thread; canais `mpsc`/`watch`/`broadcast` |
| D-Bus | `zbus` | KWin ScreenShot2/3, queryWindowInfo, KGlobalAccel, notificações, org.kde.Spectacle |
| Wayland | `wayland-client`, `wayland-protocols`, protocolo `zkde_screencast_unstable_v1` (XML do `plasma-wayland-protocols`), `smithay-client-toolkit` (se necessário) | Overlay nativo só na Trilha B; na Trilha A o overlay é QML/LayerShellQt |
| Captura X11 | `x11rb` (features `xfixes`, `randr`, `xproto`, `composite` se preciso) | Sem Xlib/XCB C |
| PipeWire/encoders | `pipewire-rs`, `gstreamer-rs` (+ plugins `vpx`, `x264`/`openh264`, `webp`, `gif`, `opus`, `aac`) ou `ffmpeg-next` | Decisão no spike F0; ver ADR-0006 |
| Imagem | `image`, `png`, `jpeg-encoder`/`zune-jpeg`, `webp`, `ravif` (AVIF), `jpeg-xl`/`jxl-oxide` (JXL), `imageproc` | Suporte a encode/decode conforme matriz de formatos |
| OCR | `tesseract-sys`/`leptess` ou FFI direto para `libtesseract` | Descobrir idiomas igual ao v1 |
| QR | `rqrr` ou `quircs`/`rxing` | Suportar texto e binário |
| Sistema | `ksni` (SNI), `notify-rust` (fallback), `image` (WebP animado para bandeja), `clap`, `directories`, `tempfile`, `fs4`/`fd-lock`, `tracing`, `thiserror`, `secrecy`, `url`, `regex` | Testar bandeja real no Plasma |
| Ponte Qt | `cxx-qt`, `cxx-qt-build` | Qt 6.12+/KF6 6.33+ |
| Testes | `cargo-nextest`, `insta`, `proptest`, `tempfile`, `wiremock` (ou mock D-Bus próprio) | Snapshots de config, JSON, imagens e UI |

### 3.2 Portas e contratos

`spectacle-app` não chama SO, rede, D-Bus nem Qt diretamente; depende de portas (traits) implementadas pelos adapters ou por fakes no `spectacle-testkit`:

| Porta | Responsabilidade | Implementação real |
|---|---|---|
| `CaptureBackend` | `supported_grab_modes()`, `supported_shutter_modes()`, `grab(request) -> GrabResult`, `cancel()`; emite eventos | KWin (3/2), XCB, Null |
| `RecordBackend` | modos/formatos suportados, `start(RecordRequest)`, `finish()`, estados, tempo, seleção interativa, frame budget | KWin/Wayland/PipeWire, Null |
| `SettingsStore` | ler/escrever/observar chaves tipadas; defaults; migrações; preservar desconhecidas | `spectacle-config` |
| `AnnotationBridge` | carregar imagem base, limpar, recortar, renderizar, estado de edição, ferramenta/seleção, undo/redo | shim KQuickImageEditor |
| `FileDialogService` | Salvar como imagem/vídeo, escolher pasta, seletor Open-with | shim Qt/KIO |
| `ClipboardService` | copiar imagem (MIME + hint Klipper + suggested filename), copiar texto/caminho, checar se já possui imagem | shim `KSystemClipboard`/`QMimeData` |
| `RemoteSaveService` | salvar local/remoto (KIO), mover/copiar vídeo, `KRecentDocument`, abrir pasta | shim KIO + `RecentDocuments` Rust local |
| `PrintService` | diálogo de impressão + desenhar imagem | shim `QPrintDialog`/`QPrinter` |
| `Notifier` | notificações dos 5 eventos, ações (Open, Annotate, Open in Text Editor), URLs, manter processo vivo | KNotification via shim ou D-Bus |
| `TrayService` | ícone animado de gravação, tooltip/subtítulo, clique para finalizar | `ksni` (Rust) |
| `GlobalShortcuts` | registrar 10 ações + defaults + atalho atual do modo | D-Bus KGlobalAccel |
| `MenuHost` | renderizar menus Qt ancorados em `QQuickItem` a partir de um modelo de menu Rust | shim `SpectacleMenu` |
| `WindowHost` | criar/fechar/mostrar janelas Capture/Viewer/Dialog, título, visibilidade em massa, token de ativação, drag | QML + `qt-shim` mínimo |
| `OcrEngine` | disponibilidade, status, idiomas, reconhecer (configurado ou avulso), cancelar/timeout | `spectacle-ocr` |
| `QrScanner` | decodificar QR em background | `spectacle-qr` |
| `Clock`/`TempWorkspace` | tempo testável; diretório `Spectacle.XXXXXX` com lock, limpeza e permissões | tokio time / FS |
| `LauncherProgress` | sinal Unity LauncherEntry | zbus |
| `I18n` | mensagens de UI/domínio com contexto e argumentos | KI18n no QML/shim; IDs estruturados no Rust |

**Modelo de eventos:** a UI e o D-Bus enviam `AppCommand` para um **ator** (`AppActor`) que possui o estado da aplicação; o ator publica `AppEvent` (snapshot + eventos pontuais) para assinantes (ponte QML, D-Bus, tray). Nenhum estado mutável compartilhado sem dono; leituras de UI usam snapshot imutável ou propriedades notificadas.

**Erros:** `DomainError` com variantes tipadas (`Cancelled`, `UnsupportedMode`, `BackendUnavailable`, `GrabFailed`, `RecordingFailed`, `OcrUnavailable`, `OcrTimeout`, `InvalidLanguage`, `SaveFailed`, `InvalidTemplate`, `InvalidCliArgument`, `ConfigCorrupt`, …). Cada variante carrega uma `message_id` + argumentos; o shim traduz com KI18n. O texto técnico vai para `tracing` e nunca é perdido.

### 3.3 Máquinas de estado

**Captura (imagem):**

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> WaitingClick: takeNewScreenshot(-1 / backend OnClick)
  Idle --> CountingDown: takeNewScreenshot(timeout > 0)
  Idle --> Hidden: takeNewScreenshot(0)
  WaitingClick --> Grabbing: clique válido
  WaitingClick --> Idle: cancelar
  CountingDown --> CountingDown: tick (título, progresso, Unity, esconde em <=500ms)
  CountingDown --> Grabbing: timeout
  CountingDown --> Idle: cancelar
  Hidden --> Grabbing: capture
  Grabbing --> Viewer: imagem pronta
  Grabbing --> Cropping: newCroppableScreenshotTaken
  Grabbing --> Error: falha
  Grabbing --> Idle: cancelado
  Cropping --> Exporting: SelectionEditor.accepted (imagem)
  Cropping --> RecordingSetup: SelectionEditor.accepted (vídeo)
  Cropping --> Viewer: cancelado (se returnToViewer)
  Cropping --> Idle: cancelado (sem viewer)
  Viewer --> Exporting: salvar/copiar/imprimir/OCR/DnD
  Exporting --> Viewer: concluído (ou fecha se quitAfterSaveCopyExport)
  Exporting --> Idle: modo Background/DBus
  Error --> Idle: notificar + allDone (background/dbus) ou mensagem inline
```

**Gravação:**

```mermaid
stateDiagram-v2
  [*] --> NotRecording
  NotRecording --> Selecting: startRecording(Screen|Window) sem opções
  NotRecording --> RegionSelecting: startRecording(Region) sem rect
  Selecting --> NotRecording: UserCancel / erro queryWindowInfo
  Selecting --> Starting: queryWindowInfo ok
  RegionSelecting --> Starting: overlay aceito (rect)
  RegionSelecting --> NotRecording: cancelado
  Starting --> Recording: stream created + PipeWire recording
  Starting --> NotRecording: erro
  Recording --> Rendering: finishRecording (tray, atalho, botão, ativação)
  Recording --> NotRecording: stream fechado/erro (recordingFailed)
  Rendering --> Finished: PipeWire Idle
  Finished --> NotRecording: recordingSaved → exportVideo → reopen state
```

### 3.4 Ponte CXX-Qt, QML e `qt-shim`

**Princípio:** o QML continua sendo o mesmo (import `org.kde.spectacle.private`), com o mínimo de mudanças possível. Onde o QML fala com um símbolo C++, o símbolo passa a ser um objeto/modelo Rust registrado via CXX-Qt, ou um shim C++ mínimo que apenas repassa chamadas ao Rust.

| Símbolo usado no QML | Hoje | Na Trilha A | Observação |
|---|---|---|---|
| `SpectacleCore` | QObject C++ singleton | QObject Rust (CXX-Qt) + ator | Propriedades, `Q_INVOKABLE`s e sinais com os mesmos nomes |
| `Settings` | objeto gerado pelo KConfigXT | QObject Rust com propriedades `includePointer`, `captureDelay`, … | Liga ao `spectacle-config`; notifica mudanças |
| `Geometry` | QObject C++ singleton | QObject Rust singleton | Funções puras de `spectacle-domain` expostas com a mesma assinatura QML |
| `CaptureModeModel` / `RecordingModeModel` | `QAbstractListModel` C++ | `QAbstractListModel` Rust (CXX-Qt) | Papéis `captureMode`/`shortcuts`/`display`/`recordingMode` |
| `SelectionEditor` / `Selection` | QObject C++ | QObject Rust | Lógica de seleção/handles/teclado/mouse 100% Rust |
| `InlineMessageModel` | QAbstractListModel C++ | QAbstractListModel Rust | Push/pop/clear com regras de substituição idênticas |
| `ImagePlatform` / `VideoPlatform` | QObject C++ abstrato | Proxy QObject Rust sobre o backend ativo | Expõe `supportedGrabModes`, `supportedShutterModes`, `supportedRecordingModes`, `supportedFormats`, `recordedTime`, `isRecording`, `recordingState`, `formatForPath`, `formatSupportsAudio` |
| `AnnotationDocument` / `AnnotationTool` | KQuickImageEditor C++ | Mantidos (shim) | `SpectacleCore.annotationDocument` continua apontando para o objeto C++; Rust chama o bridge |
| `ExportMenu`, `OptionsMenu`, `ScreenshotModeMenu`, `RecordingModeMenu`, `HelpMenu` | QMenu C++ singleton QML | Modelo de menu em Rust + shim `SpectacleMenu` | Mantém aparência Qt/KDE e ancoragem Wayland/X11; itens e ações vêm do Rust |
| `CaptureWindow`/`ViewerWindow`/`SpectacleWindow` | QQuickView C++ | Shell QML continua Qt; vida útil/visibilidade/títulos comandados pelo Rust | QML carrega os mesmos arquivos; janela mínima C++ para QQuickView/atalhos |
| `QmlUtils` | QML singleton | QML mantido | — |

**Shims C++ previstos (`qt-shim/`) — orçamento meta ≤ 1.500 linhas:**

| Shim | Por que existe | Regra |
|---|---|---|
| `kquickimageeditor_bridge` | Propriedade `QObject*` de `AnnotationDocument`, sinais e chamadas de render/crop/clear | Só traduz chamadas; nenhuma regra de negócio |
| `spectacle_menu_host` + `SpectacleMenu`/`SpectacleWindow` | `QMenu` ancorado em `QQuickItem`; flags Wayland; `QQuickView` e atalhos padrão | Recebe modelo de menu do Rust |
| `kio_bridge` | `KIO` para remote save, mover/copiar vídeo, abrir pasta, recentes, Open-with, Purpose | Operações passam parâmetros e devolvem resultado/erro ao Rust |
| `dialog_bridge` | `QFileDialog` (filtros MIME), `QPrintDialog`/`QPrinter`, `QColorDialog`, `QFontDialog`, `KMessageBox` | UI nativa; dados/validação no Rust |
| `clipboard_bridge` | `KSystemClipboard` + `QMimeData` (MIME `image/<fmt>`, `x-kde-force-image-copy`, suggested filename) | Mantém compatibilidade com Klipper |
| `notification_bridge` | `KNotification` com eventos do `notifyrc`, ações e histórico | Pode ser substituído por D-Bus se comprovar paridade |
| `settings_dialog_host` | `KConfigDialog`, `KShortcutsEditor`, 3 `.ui` | Páginas ligadas ao modelo Rust (`spectacle-config`); sem lógica de negócio |
| `help_bridge` | `KHelpMenu`, `KAboutData`, troca de idioma | — |

**Threading e event loop:**

- A **thread principal Qt** é a única que toca QObject/QML/janelas/menus/clipboard/diálogos.
- O `AppActor` roda em um runtime **Tokio** próprio (ou workers); comandos chegam por canais; eventos são entregues à thread Qt via `QMetaObject::invokeMethod(..., Qt::QueuedConnection)` (CXX-Qt `qt_thread`/`spawn`).
- Operações bloqueantes (encode/decode, leitura de imagens, OCR/Tesseract, hashing, leitura de fd via `mmap`, FS, PipeWire setup) rodam em `spawn_blocking`/threads dedicadas.
- **Nunca** segurar `Mutex` através de `.await`; usar `Arc<...>` + mensagens.
- Cancelamento via `CancellationToken` por operação (fechar janela, trocar de captura, cancelar OCR, sair); resultados tardios são descartados por geração (`generation_id`).
- O atraso de captura roda no ator com tick de ~16–33 ms para progresso suave; o título e o sinal Unity são atualizados no mesmo tick (com throttle se necessário).
- Encerramento: parar runtime, cancelar tokens, aguardar threads de OCR/gravação, fechar PipeWire/temp dir com segurança.

**Build:** `cargo build --release` compila o workspace; `cxx-qt-build` gera a ponte e links Qt/KF6; os arquivos QML/recursos podem ser embutidos via `include_bytes!`/qrc gerado ou instalados no diretório de QML. CMake/CPack (ou `just`/`cargo-packager`) cuidam de instalação, traduções (`ki18n_install`), `.desktop`, D-Bus service, `notifyrc` e empacotamento por distro. O build C++ atual continua no repositório de referência (`legacy/` ou branch `v1.x`) durante a migração.

### 3.5 Dados, configuração e compatibilidade

- **Leitura/escrita de `spectaclerc`:** o `spectacle-config` usa um `SettingsStore` compatível com KConfig. Na F1, verificar empiricamente como o KConfig serializa enums, `RectF`, `Url`, `StringList` e `QFont` (o teste é round-trip com arquivos gerados pelo Spectacle C++); se houver qualquer diferença, usar o shim `KConfig` como backend de persistência e manter o modelo tipado em Rust.
- **Chaves desconhecidas:** preservadas (o app pode coexistir com plugins/versões futuras). **Nunca** reescrever o arquivo inteiro a partir de um schema fechado que descarte o que não conhece.
- **Migrações:** reproduzir os 5 `kconf_update` (24.02.0 e 24.05.2) uma única vez, com marca de versão; ler `update_info` existente sem corromper; testar arquivos legados (v5, 24.02, 24.05, 6.8.4).
- **Pastas traduzidas:** `translatedScreenshotsFolder`/`translatedScreencastsFolder` são gravados uma vez; o Rust deve ler e respeitar.
- **Config da KQuickImageEditor:** as preferências de ferramenta (larguras, cores, fontes, sombras) vivem no grupo `[Annotations]` do próprio `spectaclerc` (mesmo arquivo e ciclo de escrita do KSharedConfig); na Trilha A continuam sendo lidas/escritas pela biblioteca; na Trilha B ler/gravar o mesmo grupo.
- **Diretório temporário:** mesmo padrão `$TMPDIR/Spectacle.XXXXXX`, com `lockfile`; limpeza de diretórios antigos sem lock; permissões `ReadUser` no temp de imagem; vídeo em temp e move atômico para o destino.
- **Paridade de imagem:** comparar pixels decodificados (não bytes comprimidos) entre C++ e Rust para PNG/JPEG/WebP/AVIF/JXL e para recortes/DPR; registrar diferenças inevitáveis de encoder (ex.: versões de libwebp/libjxl) como tolerância aprovada.
- **Versão do app:** binário Rust começa em `2.0.0` (ou `spectacle-rs 1.0.0` com “base Spectacle 6.8.80”) e **não** finge ser 6.8.80; `--version` deve deixar claro o que é. Pacote entra em conflito/substitui `spectacle` do distro apenas no cutover.

### 3.6 Segurança, robustez e observabilidade

- `#![forbid(unsafe_code)]` em todos os crates próprios; `unsafe` permitido apenas em módulos FFI mínimos (Tesseract/PipeWire/GStreamer/Qt bridge) com justificativa e revisão dedicada.
- **FFI e memória:** validar `mmap` do fd KWin (tamanho `stride × height` contra overflow), fechar fds, limites de imagem (evitar OOM em imagens maliciosas), validar entradas de OCR/QR.
- **Config/FS:** escrita atômica (tmp + fsync + rename); não seguir symlinks onde o v1 não segue; lidar com permissão negada, disco cheio, arquivo existente e nomes Unicode/inválidos.
- **Segredos:** não há tokens no Spectacle; logs não devem vazar conteúdo de OCR, caminhos sensíveis ou imagens.
- **Observabilidade:** `tracing` com categorias equivalentes ao `SPECTACLE_LOG` (`spectacle`), níveis via `QT_LOGGING_RULES`-like env (`SPECTACLE_LOG`), log em stderr/journal; buffer de eventos para diagnóstico; `--debug` opcional.

---

## 4. Inventário de paridade

O inventário completo está em [`MATRIZ-PARIDADE.md`](MATRIZ-PARIDADE.md), com **495 itens** de paridade (todos pendentes no início), IDs estáveis, fonte no v1, alvo na Trilha A e status. Distribuição por seção: **CLI 32 · DB 21 · CAP 36 · OVL 38 · ANN 40 · EXP 46 · REC 38 · OCR 28 · UID 24 · UIV 36 · SET 33 · MNU 26 · SYS 25 · CFG 45 · I18N 13 · PKG 14**. Seções:

| Seção | Cobre |
|---|---|
| `CLI` | 23 opções do snapshot, ajuda/versão, precedência de modos, alias legado `-t` |
| `DB` | 10 métodos + 4 sinais D-Bus, instância única, ativação, `StartAgent` |
| `CAP` | Modos, backends KWin/XCB/Null, flags, atraso, on-click, DPR/multi-monitor, metadados |
| `OVL` | Overlay de região: máscaras, seleção, alças, lupa, teclado, barras flutuantes, gravação de região |
| `ANN` | 13 ferramentas, opções, undo/redo, crop, seleção, texto, cores/fontes, zoom/pan |
| `EXP` | Ações de exportação, templates, auto-incremento, formatos/qualidade, temp, clipboard, DnD, QR, print, KIO |
| `REC` | Modos, formatos/encoders, áudio, pipeline KWin/PipeWire, bandeja, notificações, player, erros |
| `OCR` | Tesseract, idiomas/limites/fallback, timeout, cópia, notificação, menu, Preferências, pós-OCR |
| `UID` | DialogPage (abas, modos, opções, botões) |
| `UIV` | ViewerPage: toolbar, modos, anotação, player, zoom, títulos, tamanho |
| `SET` | Preferências: 4 páginas, todas as chaves, widgets, validações, OCR, atalhos |
| `MNU` | 5 menus, ajuda, diálogos (arquivo, impressão, cor, fonte, sobre, bug, idioma) |
| `SYS` | Desktop actions, atalhos globais, notificações, launcher, recentes, sessão, temas/ícones |
| `CFG` | 4 grupos + chaves, defaults, migrações, KQuickImageEditor, temp/locks |
| `I18N` | 58 catálogos, domínio, RTL, acessibilidade, foco/teclado |
| `PKG` | Empacotamento, instalação, conflito/substituição, release, rollback |

**Como usar:** cada PR referencia IDs da matriz; nenhum item fecha sem teste + evidência; o status só muda para ✅ com o link do teste/PR. A matriz é atualizada no mesmo PR da mudança.
---

## 5. Workflow completo

### 5.1 Premissas de execução

- **Repositório:** novo repositório `spectacle-rs` (ou branch `rewrite/rust` no fork), com o código C++ congelado em `legacy/` ou na branch `v1.x` como oráculo. O repositório precisa continuar compilável e executável durante toda a migração.
- **Equipe de referência:** 2 devs Rust (núcleo/plataforma), 1 dev Qt/QML/KDE (casca, shims, UI), QA compartilhado (testes de paridade/UI). Um tech lead acumula arquitetura e revisão de ADRs.
- **Ritmo:** sprints de 1 semana; toda sexta-feira a matriz é atualizada e o CI completo roda. PRs pequenos, com um ou poucos IDs da matriz.
- **Ambientes de teste:**
  - **A — KWin Wayland com ScreenShot3** (máquina/VM/container gráfico): captura, overlay, gravação, bandeja, notificações;
  - **B — KWin 6.8.4 (ScreenShot2)** (máquina local atual): valida fallback;
  - **C — X11 (Xvfb/Xephyr + WM):** captura XCB, on-click, sombra, modalidades;
  - **D — headless:** domínio, config, filename, export, OCR, QR, CLI, D-Bus com mocks.
- **Ferramentas de UI:** testes de UI via QML Test/AT-SPI quando possível; screenshots reproduzíveis com tema Breeze claro/escuro, fonte e escala fixas; para capturas reais, usar driver de input (ydotool/xdotool no X11, `kdotool`/virtuoso ou testes internos com backend fake no Wayland). Nenhum gate depende de “olhei e pareceu bom”.
- **Definition of Done (DoD) de qualquer PR:** código + testes + item(ns) da matriz atualizados + documentação/ADR se mudar decisão + sem warnings de clippy/fmt + revisão de outra pessoa + evidência anexada (saída de teste, screenshot ou fixture).

### 5.2 Fases em detalhe

#### F0 — Preparação, baseline e spikes (1–2 semanas)

**Objetivo:** congelar o comportamento do C++ como oráculo e provar que as peças técnicas críticas funcionam antes de escrever o app.

**Entregáveis:**
- Snapshot 6.8.80 congelado (tag `oracle-6.8.80`), binário C++ de referência (build do snapshot ou 6.8.4 instalado) e script para executá-lo em ambiente controlado;
- pasta `tests/fixtures/` com: ajuda da CLI, introspecção D-Bus, `.desktop`, `.notifyrc`, `spectaclerc` padrão e com cada opção alterada, arquivos de config legados, screenshots de referência (DialogPage nas 2 abas, Viewer normal, Viewer editando, Viewer vídeo, Overlay vazio/seleção/anotando/gravando, Preferências nas 4 páginas, menus Export/Options/Screenshot Modes/Recording Modes/Help, notificações, bandeja);
- resultados dos spikes 1–4 (abaixo);
- workspace vazio com `cargo fmt`, `clippy -D warnings`, `cargo test`, `cargo deny` e CI;
- ADRs 0001–0013 registradas; `MATRIZ-PARIDADE.md` inicial; backlog priorizado por IDs.

**Spikes obrigatórios (timebox: 2 dias cada):**
1. **CXX-Qt + QML real:** criar um binário mínimo que registra um singleton Rust, carrega uma cópia de `DialogPage.qml` com Kirigami e faz um botão chamar um slot Rust; testar propriedades notificadas, `QAbstractListModel` Rust e ponteiro para `AnnotationDocument` (via shim). Se CXX-Qt não suportar algum requisito, avaliar `qmetaobject` crate ou shims C++ adicionais e registrar ADR até o fim da F0.
2. **KWin ScreenShot3 + ScreenShot2:** cliente zbus Rust capturando área/tela/workspace via ScreenShot3 (em ambiente com KWin compatível) e via ScreenShot2 no KWin 6.8.4 local; validar leitura de memfd, formato, DPR, metadados e timeout. Confirmar como obter/rodar um KWin com ScreenShot3 para os testes E2E (build local, container/VM ou CI do KDE).
3. **PipeWire + encoder:** gravar 5 s de região em WebM/VP9, MP4/H.264, WebP animado e GIF, com e sem áudio de sistema/microfone, usando `zkde_screencast_unstable_v1` + `pipewire-rs` + GStreamer-rs e/ou FFmpeg. Medir CPU, RAM, latência e qualidade; decidir biblioteca de encoding (ADR-0006).
4. **Menu/Overlay híbridos:** abrir um `QMenu` C++ ancorado a um botão QML em Wayland e X11 via shim; confirmar que o overlay/fullscreen e os diálogos continuam funcionando com o processo Cargo.

**Portão de saída:** baseline arquivado e reproduzível; 4 spikes com evidência e decisão registrada; workspace compila e CI está verde; nenhum risco crítico sem mitigação.

---

#### F1 — Domínio, contratos e configuração (2 semanas)

**Objetivo:** ter o “cérebro puro” do Spectacle em Rust e ler/escrever a configuração do usuário sem perder nada.

**Entregáveis:**
- `spectacle-domain`: enums (`CaptureMode`, `GrabMode`, `ShutterMode`, `RecordingMode`, `VideoFormat`, `ExportAction`, `LaunchAction`, `ClipboardGroup`, `ShowMagnifier`, `RememberSelectionRect` etc.), `SelectionRect`, helpers de geometria (porte de `Geometry`), `FileNameTemplate` (34 placeholders + `<#>` + título + truncamento), `ImageMeta`, `DomainError`;
- `spectacle-config`: schema com todas as chaves/defaults da tabela 1.13, leitura/escrita compatível, migrações dos 5 `kconf_update`, preservação de chaves desconhecidas, pastas traduzidas uma vez;
- `spectacle-testkit`: relógio falso, FS temporário, fixtures de config;
- QML `Settings` Rust funcionando no spike (propriedades com os mesmos nomes).

**Atividades/testes:**
- Portar `FilenameTest` (6 funções) e ampliar: todos os 34 placeholders, 12h/24h, locale `pt_BR`/`en`, múltiplos `<#>`, subpastas, título vazio/com barras, colisões `-1`/`-2`, `OVERFLOW`, truncamento 230;
- Golden tests de config: arquivo default, cada opção alterada, arquivos legados (pré-24.02, 24.02, 24.05, 6.8.4) e arquivo com chaves desconhecidas; round-trip C++ → Rust → C++;
- Testes de propriedades para geometria (normalização, bounds, clipping, DPR round/ceil/floor, contains/intersects);
- Comprovar como o KConfig grava enums/Url/RectF/StringList; se necessário, usar o shim KConfig.

**Portão de saída:** 100% dos testes de filename verdes; round-trip de config aprovado nos 4 cenários; nenhuma chave desconhecida perdida; migrações idempotentes; `cargo test` + clippy verdes.

---

#### F2 — Captura de imagem: KWin e X11 (2–3 semanas)

**Objetivo:** substituir `ImagePlatform*` por backends Rust com paridade de imagem e metadados.

**Entregáveis:**
- `spectacle-capture` (porta + tipos `GrabRequest`, `GrabResult`, `CapturedImage`, `CaptureError`);
- `spectacle-capture-kwin`:
  - ScreenShot3: `CaptureArea`, `CaptureInteractive` (janela), `CaptureScreen`, `CaptureActiveWindow`, `CaptureActiveScreen`, `CaptureWorkspace`; flags `IncludeCursor/Decoration/NativeSize/IncludeShadow`; metadata; timeout 4 s/60 s; cancelamento; `mmap` + `munmap`; combinação multi-monitor com `subGeometryList`; DPR;
  - ScreenShot2 fallback para KWin sem ScreenShot3 (mesmos modos possíveis; documentar diferenças);
- `spectacle-capture-xcb`: `x11rb` com todos os modos, janela ativa (EWMH), janela sob cursor + pai transiente, cursor via XFixes, monitores via RandR, decorações/geometria, sombra aproximada (20 px blur, margem 40 px), captura por clique (grab de ponteiro + cursor), `CurrentScreen` só com >1 tela;
- `ImagePlatformNull` (erro amigável);
- `spectacle-testkit`: backend fake roteirizável (imagem + metadados + atraso + cancelamento).

**Testes:**
- Para cada modo e combinação de flags: captura real comparada com o C++ (SSIM/diff de pixels com tolerância para cursor/sombra/antialiasing), dimensões, DPR, `windowTitle`, `screen`, `logicalXY`, `subGeometryList`;
- Multi-monitor sintético: 2–3 telas com DPRs 1,0 / 1,25 / 1,5 / 2,0, layouts negativos, recorte cruzando telas, verificação do reescalonamento na exportação;
- Cancelamento (`CaptureInteractive`), timeout, backend ausente, serviço KWin caindo, fd inválido/truncado, formato desconhecido;
- X11: janela sob cursor com popup + pai, janela ativa, clique (botão 1 captura; 2/3/4/5 cancela/rearma), sem compositing, foco;
- Teste no KWin 6.8.4 local (ScreenShot2) e no KWin com ScreenShot3.

**Portão de saída:** todos os itens `CAP` verdes; nenhum vazamento de fd/mmap; nenhum crash em erros; fallback ScreenShot2 validado no ambiente local.

---

#### F3 — Casca QML/CXX-Qt, overlay e seleção (2–3 semanas)

**Objetivo:** rodar a interface real (QML) sobre o núcleo Rust, com backend fake, e portar toda a interação de região.

**Entregáveis:**
- `spectacle-qt` com `SpectacleCore`, `Settings`, `Geometry`, `CaptureModeModel`, `RecordingModeModel`, `SelectionEditor`, `Selection`, `InlineMessageModel`, proxies `ImagePlatform`/`VideoPlatform`;
- `qt-shim` mínimo para `SpectacleWindow`/`CaptureWindow`/`ViewerWindow` (QQuickView, títulos, atalhos, flags) e `AnnotationEditor` com `AnnotationDocument` real ou stub;
- `CaptureOverlay.qml` funcionando com seleção real (8 alças, mouse, teclado, lupa, release-to-capture, double-click, right-click, título, barras), conectada ao Rust;
- telas `DialogPage` e `ViewerPage` navegáveis com backend fake (captura fake → overlay → imagem → viewer);
- screenshots de referência comparados com o C++.

**Atividades/testes:**
- Testes de UI com `QML Test`/driver interno: clicar em cada botão, conferir propriedades e texto; foco e tab order; RTL (`QT_LAYOUT_DIRECTION=RTL`); tema claro/escuro;
- Testes de unidade Rust para `SelectionEditor` (mouse/teclado, alças, DPR, remembered selection), `InlineMessageModel` (substituição por subtipo, timeouts), modelos;
- Snapshot visual de DialogPage (2 abas), ViewerPage (normal, anotando, vídeo), Overlay (vazio, selecionando, selecionado, anotando) em 1× e 1,5×/2×.

**Portão de saída:** itens `UID` e `OVL` (parte de imagem) verdes; screenshots aprovados com diferença visual aceitável (definida na F0: idealmente zero em pixels de layout, tolerância para antialiasing/fonte); nenhum símbolo QML apontando para lógica C++ antiga.

---

#### F4 — Exportação, clipboard, DnD, QR e impressão (3 semanas)

**Objetivo:** paridade total de saída de imagem e integrações de compartilhamento.

**Entregáveis:**
- `spectacle-export`: templates/auto-incremento (já da F1) integrados ao fluxo; workspace temporário `Spectacle.XXXXXX` com lock e limpeza; encode PNG/JPEG/WebP/AVIF/JXL com qualidade (PNG compressão 50; 90 default); reescalonamento por `subGeometry`; salvamento local atômico com criação de diretório; `lastImageSaveLocation`/`lastImageSaveAsLocation`; recentes; vídeo export (move/copy);
- shims: `QFileDialog` com filtros MIME reais, `QPrintDialog` + `QPrinter`, `KSystemClipboard`, KIO remote save/open folder/open-with, Purpose;
- `spectacle-qr` com scan automático e mensagens inline (texto linkificado, binário);
- arrastar e soltar no viewer (imagem/vídeo) com temp + URLs + sugestão de nome;
- `autoExportActions` e fluxos de saída (`quitAfterSaveCopyExport`, background/DBus sem GUI, notificação adiada);
- integração das mensagens inline de salvamento/cópia/erro.

**Testes:**
- Matriz de exportação: para cada ação (Save, SaveAs, CopyImage, CopyPath, combinações) × modo (Gui, Background, DBus) × formato × existência de arquivo × caminho local/remoto → verificar arquivos, clipboard, config, notificação, código de saída;
- Decodificação e comparação de pixels contra o C++ para cada formato; teste de qualidade 0/50/90/100; PNG sem perda; nomes com locale;
- Save As com cada filtro MIME disponível; extensão trocando formato; Cancelar; sobrescrita; diretório inexistente; permissão negada; disco cheio simulado (fake FS);
- Clipboard real no Plasma: colar em app que aceita imagem (Klipper incluído), `x-kde-suggestedfilename`, caminho; verificar deduplicação quando já é dono do clipboard;
- QR: texto, URL, binário, imagem sem QR, imagem grande; copiar conteúdo;
- Print: smoke com `QPrintDialog` (fake printer), imagem escalada/centralizada;
- DnD: para gerenciador de arquivos, app de imagem e campo de texto (URL/caminho), usando arquivo temporário com permissão correta; Purpose se disponível.

**Portão de saída:** todos os itens `EXP` e `QR` (na matriz `EXP`) verdes; nenhuma diferença de comportamento observável nos fluxos de saída.

---

#### F5 — Gravação de tela, bandeja e player (3–4 semanas)

**Objetivo:** paridade de gravação em Wayland/KWin com PipeWire, áudio, formatos, bandeja, notificações e player.

**Entregáveis:**
- `spectacle-record` (máquina de estados, formatos/extensão/áudio, frame budget, nomes/temp);
- `spectacle-record-kwin`: `queryWindowInfo` via zbus; seleção de tela/janela; protocolo `zkde_screencast_unstable_v1` v5 gerado via wayland-scanner/bindgen; `stream_output`/`stream_window`/`stream_region`; `pipewire-rs`; pipeline de encode (decisão da F0) para VP9/WebM, H.264 Main/Baseline/MP4, WebP animado, GIF; áudio sistema/microfone (Opus/AAC) quando suportado; frame budget adaptativo (75% da memória livre, 5 s);
- overlay em modo vídeo (região): janela transparente para input, layer overlay, contorno; barra Gravar/Cancelar; finalização por bandeja/atalho;
- `ksni` para bandeja (ícones WebP animados start/pulse/static; fallback `media-record` com aviso; tooltip/subtítulo; clique finaliza);
- notificações `recordingStarted`, `recordingSaveInProgress`, `recordingSaved` com comportamentos e tempos;
- `RecordingView` (player) ligado ao vídeo atual; exportação automática para `Videos/Screencasts` (ou `-o`); `X11`/sem suporte → aba e menu desabilitados com tooltip;
- erros: cancelamento do KWin, stream fechado, formato/arquivo inválido, diretório indisponível, segunda gravação concorrente, ativação durante gravação (finaliza).

**Testes:**
- Gravar fixtures reais de 3–5 s para cada formato, com/sem ponteiro, com/sem áudio (se dispositivos disponíveis; senão usar PipeWire virtual/null sink); validar contêiner/codec/duração/resolução via `ffprobe`/GStreamer; comparação visual de frames;
- Testes de estado unitários (todos os caminhos da máquina de estados) e de integração com KWin/PipeWire reais;
- Teste de bandeja em Plasma (SNI): ícone aparece, anima, clique finaliza; ausência de watcher SNI → fallback sem crash;
- Player: WebM/MP4 (play/pause/seek/tempo/áudio) e GIF/WebP (play/pause sem seek); redimensionamento; drag do viewer;
- Estresse: 1080p e 4K por 30 s, medir CPU/RAM/queda de frames; memória disponível baixa → frame budget mínimo 3; janela-alvo fechada durante gravação; tela desconectada;
- Regressão: gravar não pode vazar handles/fds; finalizar sempre libera `QEventLoopLocker`.

**Portão de saída:** todos os itens `REC` verdes; nenhum vazamento; gravação de região+tela+janela aprovada em KWin; X11 com comportamento de indisponibilidade idêntico.

---

#### F6 — OCR e integração do editor de anotações (2 semanas)

**Objetivo:** paridade de OCR e de todos os fluxos de anotação usando o KQuickImageEditor como biblioteca externa.

**Entregáveis:**
- `spectacle-ocr`: worker dedicado (thread ou pool), init assíncrono, descoberta de `traineddata` (respeitando `TESSDATA_PREFIX`/datapath), exclusão de `osd`, mapa de nomes/localização, limites 1–4, fallback persistido, timeout 30 s, reconhecimento configurado e avulso (restaurando idiomas), cópia para clipboard, status/eventos;
- integração na UI: botão Extract Text (viewer/overlay), mensagens inline de OCR, notificação `ocrTextExtracted` com ação "Open in Text Editor" (arquivo `spectacle_ocr_yyyyMMdd_HHmmss.txt` em temp, `OpenUrlJob` com startup id, remoção do temporário), `closeAfterOcr` (pula auto-save/cópia de imagem, mantém cópia do texto e fecha após notificação), submenu "Extract Text by Language" no Export menu, seletor de idiomas nas Preferências;
- `AnnotationBridge`: sincronização 400 ms via `repaintNeeded` → `renderToImage` → `logicalXY` → ExportManager; `syncExportImage` forçado antes de qualquer export; `setBaseImage`, `clearAnnotations`, `cropCanvas`, `selectedItem`, `deleteSelectedItem`, undo/redo, commit de mudanças (timer 250 ms), diálogos de cor/fonte aplicando à ferramenta ou ao item selecionado;
- toolbar de anotações e de opções ligadas ao `AnnotationDocument`/shim; 13 ferramentas; CropTool; TextTool; Zoom/Pan; estado `isFullscreenCapture` (Crop → None).

**Testes:**
- OCR: imagens com texto em inglês (e outro idioma se instalado), sem texto, imagem nula, engine indisponível, timeout (mock), idioma inválido, troca de idioma avulso e restauração, limite de 4, fallback persistido, `closeAfterOcr` com e sem auto-save, notificação/ação de abrir texto, menu de idiomas;
- Anotação: para cada ferramenta, desenhar via eventos sintéticos e comparar render com o C++ (ou com o próprio KQuickImageEditor via oráculo); visibilidade de opções por ferramenta; alterar opções em item selecionado; Undo/Redo; Crop; texto com Enter/Delete; troca de cor/fonte; zoom/pan; sync forçado antes de exportar; seleção via overlay e via viewer;
- Teste de regressão: “editar existente” (`-E`) abre imagem no viewer em modo anotação com título `arquivo`; OCR + closeAfterOcr.

**Portão de saída:** todos os itens `OCR` e `ANN` verdes; zero diferença de renderização atribuível ao Rust (o KQuickImageEditor continua sendo o renderizador).

---

#### F7 — Integrações KDE, Preferências, CLI, i18n e acessibilidade (2–3 semanas)

**Objetivo:** fechar tudo que faz o Spectacle ser um app KDE de primeira classe.

**Entregáveis:**
- **CLI:** `clap` com as 23 opções (nomes curtos/longos, argumentos, ajuda), precedência Gui/DBus/Background, `--version`/`--author`/`--license`, opção legada `-t` como alias depreciado; código de saída e mensagens de erro (stderr) equivalentes; `SPECTACLE_IMAGE_PLATFORM`/`SPECTACLE_VIDEO_PLATFORM` para testes;
- **D-Bus:** serviço `org.kde.Spectacle` em `/` com os 10 métodos e 4 sinais; argumentos `-1/0/1`; `StartAgent` (decisão ADR-0013); `KDBusService::Unique` equivalente (nome único + encaminhamento de ativação/argumentos/ação) e `--new-instance`; `DBusActivatable=true`; desktop actions;
- **Atalhos globais:** registro das 10 ações no KGlobalAccel via D-Bus (nomes e defaults da tabela 1.12), leitura dos atalhos atuais para menus/tooltips, integração com `KShortcutsEditor` nas Preferências; atalhos locais (Save, Save As, Copy, Print, Preferences, New, Help, Zoom, Cancel) no shell;
- **Notificações e bandeja:** todos os 5 eventos com títulos/textos/ações/tempos (ver 1.8/1.9/1.10); `QEventLoopLocker` equivalente (contador de operações que seguram o app); `Unity LauncherEntry`; recentes;
- **Menus:** Options, Screenshot Modes, Recording Modes, Export (pasta padrão, imprimir, OCR por idioma, Purpose, apps `image/png`, Other Application), Help (Handbook, What's This?, Report Bug, Switch Language, About Spectacle, About KDE), todos com modelo vindo do Rust e visual Qt/KDE;
- **Preferências:** 4 páginas completas (General, Image Saving, Video Saving, Shortcuts) ligadas ao `spectacle-config`, com todos os widgets/validações da seção 1.11.4; `KUrlRequester`, preview de filename, tabela de placeholders (Mostrar Mais/Menos), formatos de imagem com descrições, formatos de vídeo, seletor de OCR 1–4, Close after OCR, editor de atalhos; OK/Cancel/Apply/Reset/Help; modal/topmost;
- **Títulos, tema e janelas:** presets de título (Timer, Unsaved*, Saved, Modified, Previous, default), `logicalX/Y`, tamanho do viewer salvo/restaurado, paleta do sistema, ícones do tema, `NativeTextRendering`, token de ativação, sincronização de visibilidade das janelas de captura;
- **i18n:** QML e shims continuam usando KI18n; mensagens do Rust estruturadas com `message_id` + argumentos e traduzidas no shim/QML; 58 `.po` carregam; novas strings entram nos catálogos (ao menos `pt_BR` e `en` completos); `spectacle.notifyrc`, `.desktop` e AppStream preservados;
- **Acessibilidade:** papéis/descrições, foco forte, navegação por teclado em toolbar/menus/diálogo, RTL, contraste do tema.

**Testes:**
- `--help` comparado ao oráculo (normalizando versão/nome); cada opção com efeito verificado em backend fake; combinações e conflitos; argumentos inválidos; `-t` alias;
- D-Bus real: `busctl --user call`/cliente zbus para cada método; sinais recebidos; argumentos -1/0/1; duas instâncias (segunda encaminha); `--new-instance`; DBus activation pelo `.desktop`;
- Atalhos: registrar, consultar `shortcutNames`, simular acionamento via D-Bus `org.kde.kglobalaccel.Component.invokeShortcut` (se disponível) ou chamar `activateAction`; verificar ação correspondente;
- Preferências: alterar cada widget → aplicar → conferir `spectaclerc` e efeito no comportamento; Reset/Default; Cancelar; OCR indisponível; Formatos indisponíveis; tables de placeholder inserem tokens;
- Notificações: capturar chamadas via D-Bus mock e validar título/texto/ações/URLs/tempos; abrir ação; anotar a partir da notificação; bandeja em Plasma;
- i18n: executar em `LANG=pt_BR.UTF-8` e `LANG=en_US.UTF-8`, `LANG=ar` (RTL) e conferir screenshots sem strings quebradas/misturadas; varredura de textos não traduzidos;
- Acessibilidade: árvore AT-SPI/accessible (roles/nomes) para diálogo, viewer, overlay e preferências.

**Portão de saída:** todos os itens `CLI`, `DB`, `SET`, `MNU`, `SYS`, `CFG`, `I18N` verdes; nenhuma ação de menu sem efeito; nenhum texto hardcoded fora do catálogo.

---

#### F8 — Paridade total, beta, empacotamento e cutover (3 semanas)

**Objetivo:** provar que nada foi perdido, empacotar, lançar e manter rollback.

**Entregáveis:**
- **Harness dual-run:** scripts que executam o mesmo cenário no C++ 6.8.80 e no Rust (com backend real ou fake, relógio fixo, config isolada) e comparam: arquivos gerados (pixels/decodificação, nomes, permissões), `spectaclerc`, clipboard (via mock), chamadas D-Bus, notificações, saída CLI, código de retorno;
- **Testes de caos:** cancelar captura em cada etapa, matar processo durante gravação/renderização, fechar janela durante OCR, encher disco (fake FS), remover diretório de saída, fonte de captura desconectada, KWin reiniciando, bandeja ausente, configuração corrompida, nomes Unicode/inválidos;
- **Performance:** cold start, tempo até captura (por modo), uso de RAM ociosa, CPU em gravação 1080p/4K, latência de anotação (render 400 ms → medir), tempo de OCR; comparar com C++ e registrar baseline;
- **Pacotes:** Arch/CachyOS (`PKGBUILD`), tarball genérico com script de instalação, Flatpak (se aplicável), `.deb`/`.rpm` via CPack/embalagem; arquivos: binário, QML, `.ui`, ícones, `.desktop` com 9 ações, D-Bus service, `notifyrc`, 58 traduções, AppStream, licenças; conflito/substituição do pacote `spectacle` só no release final;
- **Beta:** `2.0.0-beta.1`/`rc` em dual-run com dados reais copiados; checklist de cutover; comunicado de migração (o que mudou, como voltar);
- **Cutover:** release `2.0.0`; tag do C++ legado; `legacy/` mantido por 1–2 releases; documentação atualizada (README, guia do usuário, ADRs, matriz 100%).

**Portão de saída (go/no-go):**
- Matriz 100% verde ou exceções explicitamente aceitas por escrito com justificativa e mitigação;
- Zero bugs P0/P1 abertos; P2 com plano;
- Dual-run aprovado em todos os cenários; performance sem regressão relevante (limites definidos na F0);
- Pacotes instalados/testados em ambiente limpo (KDE Wayland e X11) e rollback testado (reinstalar pacote do distro, ler config Rust de volta no C++);
- CI dos 3 alvos (Wayland/KWin, X11, headless) verde.

### 5.3 Sequência sugerida de PRs

1. `chore(workspace): cria workspace Rust, toolchain, CI base, ADRs e matriz`
2. `feat(domain): tipos, enums, geometria e erros`
3. `feat(domain): filename engine com placeholders, sequência e truncamento`
4. `feat(config): schema, defaults e store compatível com spectaclerc`
5. `feat(config): migrações 24.02/24.05 e golden tests`
6. `feat(capture): porta CaptureBackend, backend fake e testkit`
7. `feat(capture): backend KWin ScreenShot3 + ScreenShot2 fallback`
8. `feat(capture): backend XCB (modos, cursor, sombra, on-click)`
9. `feat(capture): combinação multi-monitor/DPR e metadados`
10. `feat(qt): workspace CXX-Qt + qt-shim + carregamento do QML`
11. `feat(selection): SelectionEditor/Selection em Rust + overlay`
12. `feat(ui): DialogPage e ViewerPage sobre backend fake`
13. `feat(export): workspace temporário, save atômico e encode de imagem`
14. `feat(export): clipboard, QR, impressão, KIO e drag-and-drop`
15. `feat(export): vídeo export (move/copy) e fluxos de saída`
16. `feat(record): máquina de estados e crate spectacle-record`
17. `feat(record): KWin screencasting + PipeWire + encoders + áudio`
18. `feat(record): bandeja, notificações e RecordingView`
19. `feat(ocr): worker Tesseract, idiomas, timeout e fallback`
20. `feat(annotation): bridge KQuickImageEditor, sync e diálogos`
21. `feat(cli): parser das 23 opções + legado -t`
22. `feat(ipc): D-Bus org.kde.Spectacle, instância única e ativação`
23. `feat(system): atalhos globais, notificações, launcher e menus`
24. `feat(settings): 4 páginas de Preferências ligadas ao Rust`
25. `feat(i18n): catálogos, pt_BR/en, RTL e acessibilidade`
26. `test(parity): harness dual-run, fixtures de caos e performance`
27. `build(pkg): PKGBUILD, tarball, CPack/Flatpak e release workflow`
28. `release: 2.0.0-beta.1 → 2.0.0-rc.1 → 2.0.0`

### 5.4 Branches, commits e releases

- Branch principal de desenvolvimento: `rewrite/rust`; `main` permanece C++ até o cutover. Proteção: PR obrigatório, CI completo, 1 revisão.
- Commits convencionais (`feat`, `fix`, `test`, `chore`, `docs`), escopo por crate/ID da matriz.
- Releases intermediárias para teste: `2.0.0-alpha.N` a cada fase concluída (com instruções de instalação em paralelo ao `spectacle` do sistema, ex.: prefixo `/opt/spectacle-rs` ou binário `spectacle-rs`), `beta`/`rc` na F8.
- A cada release alpha, gerar changelog automático e atualizar a matriz; nunca publicar como atualização do pacote do distro antes do cutover.
---

## 6. Estratégia de testes e verificação

### 6.1 Pirâmide e portões

| Camada | Ferramentas | O que cobre | Quando roda |
|---|---|---|---|
| Unitário puro | `cargo test`/`nextest` | Domínio, filename, geometria, config, regras de export/record, máquinas de estado | Todo PR |
| Integração de adapters | `nextest`, `tempfile`, `insta`, `proptest`, mocks zbus/PipeWire | FS real, D-Bus, captura X11, KWin, encoders, OCR, QR | Todo PR (headless) + nightly (KWin real) |
| Contrato/dual-run | scripts Python/Rust + binário C++ | CLI, D-Bus, config, arquivos gerados, pixels, notificações | Todo PR que toca contrato + nightly |
| UI | QML Test/driver interno + snapshots | Telas, interação, foco, RTL, temas, textos | Todo PR de UI; nightly matriz completa |
| Sistema/E2E | Sessão KWin real + X11 + Plasma | Captura real, overlay, gravação, bandeja, notificações, atalhos, clipboard | Nightly e antes de release |
| Manual exploratório | Checklist roteirizado | Hardware/áudio/DPI/GPU específicos, usabilidade | Antes de beta/RC |

### 6.2 Fixtures e oráculo

- **Oráculo principal:** binário C++ 6.8.80 compilado do snapshot; **oráculo secundário:** Spectacle 6.8.4 instalado (para capturar comportamento histórico e a opção `-t`).
- **Fixtures versionadas:** `spectaclerc` (default, cada chave, legados, corrompido), arquivos de imagem/vídeo de amostra, respostas D-Bus (KWin ScreenShot2/3, queryWindowInfo, KGlobalAccel, notificações), saída de `--help`, XML de introspecção, screenshots e gravações de referência.
- **Normalização:** campos voláteis (timestamp, PID, caminhos temporários, versão, durações de vídeo) são normalizados por relógio fixo e placeholders antes da comparação.
- **Nada de “teste manual apenas”:** todo item da matriz precisa de teste automatizado; testes manuais são complementares.

### 6.3 Casos críticos que não podem faltar

- **Filename:** os 34 placeholders, 12h/24h, `<title>` vazio/com barras, múltiplos `<#>` em posições diferentes, subpastas, colisão, overflow, truncamento 230, locales `pt_BR`/`en`.
- **Config:** round-trip com C++, migrações, chaves desconhecidas, corrupção, escrita atômica, permissões.
- **Captura:** cada modo × cada flag; cancelamento; timeout; KWin caindo; DPRs fracionários; multi-monitor com origem negativa; cursor; sombra; on-click.
- **Seleção:** criar/mover/redimensionar por mouse e teclado; limites das telas; seleção vazia; right-click; double-click; release-to-capture; remembered selection (Never/Always/UntilClosed); DPR.
- **Export:** matriz de ações; formatos e qualidade; PNG compressão 50; reescalonamento por subGeometry; temp limpo/permissões; clipboard deduplicado; caminho copiado; QR texto/binário; print; DnD; `quitAfterSaveCopyExport`.
- **Gravação:** todos os estados e transições; 4 formatos; áudio suportado/não suportado; frame budget; cancelamento; stream fechado; diretório/saída inválidos; bandeja/fallback; player; export automático.
- **OCR:** init assíncrono, sem idiomas, 1–4, fallback persistido, avulso restaura, timeout 30 s, texto vazio, falha, notificação/ação, closeAfterOcr.
- **Anotação:** 13 ferramentas, opções por ferramenta, seleção de item, undo/redo, crop, texto, cores/fontes, zoom/pan, sincronização com export.
- **Sistema:** CLI (todas as opções e erros), D-Bus (métodos/sinais/argumentos), instância única, ativação, desktop actions, atalhos globais, notificações, launcher, títulos, sessão.
- **UI:** cada tela/barra/menu/diálogo nas variantes claro/escuro, 1×/1,5×/2×, LTR/RTL, `pt_BR`/`en`; foco/teclado; textos; estados de erro/loading/vazio.

### 6.4 CI/CD

- **`ci.yml` (todo PR):** `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo nextest run --workspace` (headless); `cargo deny check`; `cargo audit`; `cargo machete`; cobertura (`cargo llvm-cov`, meta: ≥ 85% em domínio/export/config/ocr; UI excluída de linhas de pintura); build debug.
- **`ui.yml` (PRs de UI/nightly):** build release; testes QML; snapshots de UI; testes com backend fake; lint de QML (`qmllint`).
- **`integration.yml` (nightly):** sessão X11 (Xvfb) e sessão KWin Wayland (runner com GPU/software Vulkan ou máquina dedicada); captura real, gravação, bandeja, clipboard, D-Bus; dual-run.
- **`release.yml` (tags):** build em Linux (x86_64; aarch64 se possível), empacotar todos os formatos, gerar SHA-256, SBOM (cargo-cyclonedx), smoke tests em container/VM limpa, anexar ao release.
- **Evidência:** cada gate de fase publica artefato (relatório de testes, screenshots, vídeos, benchmark) linkado no PR/issue; a matriz recebe o link.

### 6.5 Benchmarks mínimos

- Cold start até janela visível (DialogPage) e até primeira captura (fullscreen/região);
- Uso de RAM ociosa e durante gravação 1080p/4K;
- CPU e frames perdidos em gravação 30 s (VP9 e H.264);
- Latência de seleção/anotação (quadro a quadro) e tempo de render após 400 ms;
- Tempo de OCR para imagem 1920×1080 em inglês;
- Tamanho do binário e tempo de build (full/incremental).

---

## 7. Riscos e mitigação

| # | Risco | Prob. | Impacto | Mitigação | Sinal de alerta |
|---|---|---|---|---|---|
| 1 | CXX-Qt não cobrir QAbstractListModel, singletons ou ponteiro para `AnnotationDocument` | Média | Alto | Spike F0; shims C++ mínimos; plano B `qmetaobject`/ponte C++; ADR antes da F3 | Spike falha ou exige hack grande |
| 2 | KWin 6.8.4 local não tem ScreenShot3 | Alta | Alto | Backend ScreenShot2 fallback (já planejado); ambiente/CI com KWin compatível para ScreenShot3 | Testes de captura só passam em fake |
| 3 | Encoders Rust (VP9/H.264/WebP/GIF/áudio) com qualidade/desempenho pior que KPipeWire | Média | Alto | Spike F5/F0; GStreamer vs FFmpeg; comparar CPU/frames/qualidade; manter pipeline isolado | Gravação 4K com queda de frames ou sem áudio |
| 4 | Diferenças de clipboard/Klipper (MIME, hints, suggested filename) | Média | Médio | Shim `KSystemClipboard`/`QMimeData`; testes reais no Plasma com Klipper | Colar imagem em app falha ou perde nome |
| 5 | KIO/Purpose sem equivalente Rust; remote save/open-with | Alta | Médio | Shims KIO/Purpose na Trilha A; na Trilha B, GIO/GVfs + portal; itens explícitos na matriz | Regressão em “Salvar como remoto”/“Abrir com” |
| 6 | Notificações e bandeja perderem histórico/animação | Média | Médio | KNotification via shim na Trilha A; `ksni` + WebP animado testado no Plasma; fallback `media-record` | Notificação sem ação “Annotate” ou ícone estático |
| 7 | i18n: strings Rust fora dos catálogos ou contexto errado | Média | Médio | IDs estruturados + KI18n no shim/QML; snapshots `pt_BR`/`en`; revisão de strings em cada PR | Texto em inglês em UI `pt_BR` |
| 8 | Regressão visual em DPI fracionário/multi-monitor | Média | Alto | Manter QML/LayerShellQt na Trilha A; fixtures de DPR; testes de screenshot; não simplificar geometria | Overlay desalinhado ou seleção com offset |
| 9 | Deriva do upstream durante a migração | Alta | Médio | Congelar snapshot 6.8.80; sincronizar manualmente só correções críticas com PR e atualização da matriz | Commits novos no C++ sem correspondência Rust |
| 10 | Escopo grande / atraso | Alta | Alto | Fases verticais e entregáveis alpha; cortar itens não essenciais só com aceite explícito; não iniciar Trilha B antes da F8 | Fase estourando > 30% sem gate |
| 11 | Dependência de QML/Kirigami/KF6 continuar sendo “C++ no build” | Certa (Trilha A) | Médio | Declarado desde o início; Trilha B definida para quem exige zero Qt | Expectativa errada do stakeholder |
| 12 | Testes de UI instáveis (Wayland/GPU/CI) | Média | Médio | Backend fake para a maioria dos testes; poucos E2E reais em runner dedicado; retries controlados; screenshots determinísticos | Flaky tests > 2% |
| 13 | Perda de configurações do usuário | Baixa | Alto | Round-trip C++ ↔ Rust; backup antes de migrar; nunca descartar chaves desconhecidas; testes com arquivos legados | Usuário relata configuração resetada |
| 14 | Cobertura insuficiente de formatos de imagem (AVIF/JXL/plugins) | Média | Médio | Lista de formatos consultada ao sistema para UI; testes por formato disponível; fallback claro se codec ausente | “Salvar como” não lista formato instalado |
| 15 | Segurança de FFI (Tesseract/PipeWire/Qt) | Baixa | Alto | Isolar em crates FFI, `forbid(unsafe_code)` no resto, validação de tamanhos, fuzz de parsers, revisão dedicada | Crash/ASAN em entradas maliciosas |
| 16 | Trilha B: overlay Wayland e UI nativa sem paridade | Alta | Alto | Só iniciar após F8; spike obrigatório F9; manter Trilha A como produto estável; decisão por evidência | Spike não consegue overlay/IME/DnD estável |

---

## 8. Empacotamento, cutover e rollback

### 8.1 Layout instalado (Trilha A)

- Binário: `/usr/bin/spectacle` (no release final; durante alphas, `/usr/bin/spectacle-rs` ou prefixo `/opt/spectacle-rs` para coexistir sem conflito de D-Bus — usar `--new-instance` e nome de serviço alternativo ou testar em VM).
- Recursos: QML (qrc embutido ou `/usr/lib/.../qml/org/kde/spectacle/private`), 3 `.ui`, ícones, `spectacle.notifyrc`, AppStream, 58 traduções, documentação.
- Sistema: `/usr/share/dbus-1/services/org.kde.spectacle.service`, `/usr/share/applications/org.kde.spectacle.desktop` (com as 9 ações), `org.kde.spectacle.appdata.xml`, `kconf_update` equivalente (ou migrações internas), `/usr/share/kglobalaccel/` se necessário.
- Dependências de runtime: Qt 6.11+ (real 6.12.1), KF6 6.30+ (real 6.33), KQuickImageEditor 0.7, KPipeWire (se o backend usar GStreamer, KPipeWire pode sair), Tesseract, plugins de imagem, LayerShellQt/Plasma Wayland Protocols.
- Formatos de pacote: `PKGBUILD` (CachyOS/Arch), tarball com script, `.deb`/`.rpm` via CPack, Flatpak manifest; opcional AppImage.
- Conflito: no cutover, o pacote declara `conflicts/replaces/provides = spectacle`; durante alpha/beta, pacote separado `spectacle-rs` que não registra `org.kde.Spectacle` para não roubar a ativação do C++.

### 8.2 Passos de cutover

1. Congelar C++ 6.8.80 na tag `oracle-6.8.80` e manter branch `v1.x` para correções críticas.
2. Publicar `2.0.0-rc.N`; rodar matriz completa, dual-run, caos, performance, acessibilidade e i18n.
3. Fazer backup das configurações do usuário de teste; instalar RC como pacote separado; executar checklist manual (captura/KWin, X11, gravação com áudio, OCR, clipboard/Klipper, notificações, atalhos, Preferências).
4. Testar rollback: desinstalar RC, reinstalar `spectacle` C++, abrir e confirmar que `spectaclerc` e pastas continuam válidos; repetir com o RC lendo o que o C++ gravou.
5. Aprovar go/no-go (seção 9). Publicar `2.0.0`; empacotar com conflito/substituição; atualizar README, docs, guia de migração e release notes.
6. Monitorar issues por 1–2 releases; manter o C++ em `legacy/` (ou tag) e um caminho de rollback documentado.
7. Só remover `legacy/` do branch principal após 2 releases estáveis sem regressões críticas.

### 8.3 Rollback

- **Usuário:** reinstalar o pacote `spectacle` do distro (versão 6.8.x); configuração e arquivos são compatíveis (testado no passo 4). Gravações em andamento não são preservadas se o processo for morto, igual ao v1.
- **Projeto:** como a Trilha A mantém a casca QML e o backend KWin pode ser trocado por feature flag (`--backend=`), é possível lançar um ponto de correção usando o binário C++ se um bug crítico aparecer em um subsistema específico.
- **Dados:** nunca apagar automaticamente backups/configs antigas; migrações são idempotentes e reversíveis por leitura (C++ ignora chaves novas; Rust mantém chaves antigas até migrar).

---

## 9. Critérios de aceitação da Trilha A (v2.0.0)

- [ ] **Matriz de paridade 100%** verde (ou exceções aceitas por escrito, com issue e mitigação) e atualizada no repositório.
- [ ] **Nenhuma lógica C++ própria**: `src/*.cpp/h` do Spectacle substituídos por Rust; C++ restante apenas em `qt-shim/` (≤ 1.500 linhas, inventariado) e `legacy/`.
- [ ] **Interface idêntica**: todas as telas, barras, menus, diálogos, campos, textos, estados e atalhos da seção 1.11 funcionando; snapshots visuais aprovados em claro/escuro, DPR 1×/1,5×/2×, LTR/RTL, `pt_BR`/`en`.
- [ ] **Captura**: 6 modos + `--scaled`, flags, atraso, on-click, multi-monitor/DPR, metadados; KWin ScreenShot3 e ScreenShot2 fallback; XCB completo.
- [ ] **Seleção/Overlay**: mouse/teclado, alças, lupa, release-to-capture, double/right-click, remembered selection, barras flutuantes, modo gravação.
- [ ] **Anotação**: 13 ferramentas, todas as opções, undo/redo, crop, texto, seleção, cores/fontes, zoom/pan, sync com exportação.
- [ ] **Exportação**: todas as ações, formatos/qualidades, templates/sequência/truncamento, temp, save atômico, clipboard/Klipper, DnD, print, KIO remoto, QR texto/binário, notificações/ações, `quitAfterSaveCopyExport`.
- [ ] **Gravação**: região/tela/janela, 4 formatos, áudio sistema/microfone, bandeja animada + fallback, notificações, player, export automático, erros/cancelamentos, X11 indisponível.
- [ ] **OCR**: Tesseract, idiomas 1–4/fallback/avulso, timeout, cópia, notificação + editor de texto, closeAfterOcr, menu por idioma, Preferências.
- [ ] **Sistema**: 23 opções CLI (+ alias `-t`), D-Bus completo, instância única/ativação, 9 desktop actions, 10 atalhos globais, 5 notificações, launcher, títulos, tamanho do viewer, sessão.
- [ ] **Preferências/Config**: 4 páginas completas; leitura/escrita/migração de `spectaclerc`; KQuickImageEditor preservado; nenhuma chave perdida.
- [ ] **i18n/acessibilidade**: 58 locales carregam; `pt_BR` e `en` completos para strings novas; foco/teclado/RTL/AT-SPI verificados.
- [ ] **Qualidade**: CI verde; `fmt`, `clippy -D warnings`, `cargo-deny`, `cargo-audit`; cobertura ≥ 85% no núcleo; sem `unsafe` nos crates próprios (exceto FFI isolado).
- [ ] **Empacotamento/release**: pacotes instaláveis e testados (Arch + tarball + CPack/Flatpak), checksums/SBOM, rollback validado, documentação e ADRs atualizados.
- [ ] **Performance**: sem regressão relevante vs C++ nos benchmarks da seção 6.5 (limites acordados na F0 e registrados).

---

## 10. Trilha B — 100% Rust sem Qt/KF6/KQuickImageEditor (se exigido)

> **Quando fazer:** somente se “migração para Rust” significar binário sem Qt/KF6/KQuickImageEditor. A Trilha A precisa estar concluída (F8) para servir de oráculo estável. Orçamento adicional: **12–18 semanas** com a mesma equipe, após spike.

### 10.1 F9 — Spike de UI nativa (2–3 semanas)

Comparar candidatos com prova de conceito do **overlay de captura** (o requisito mais difícil):

| Critério | GPUI Kit 1.1.0 | Slint | Iced |
|---|---|---|---|
| Janela transparente fullscreen por monitor em Wayland | Verificar suporte a layer-shell (ou crate Wayland separado) | Verificar | Verificar |
| Input regions / click-through na gravação de região | Requer integração Wayland | Requer | Requer |
| DPR fracionário e múltiplos monitores | Verificar | Verificar | Verificar |
| Tema Breeze / tokens visuais | Recriar tokens | Recriar | Recriar |
| Acessibilidade (AccessKit) | Verificar | Verificar | Verificar |
| IME/texto (TextTool, campos de template) | Verificar | Verificar | Verificar |
| Drag-and-drop, diálogos, bandeja | Crate externa | Crate externa | Crate externa |
| Maturidade/ecossistema | Conhecido pela equipe (GPUI Kit 1.1.0) | Maduro, declarativo | Maduro |

**Portão:** ADR com framework escolhido + PoC que abre overlay fullscreen em 2 monitores com DPR diferente, seleciona região, desenha texto e recebe clique/teclado; se nenhum atender, a Trilha B não prossegue e a Trilha A permanece como produto.

### 10.2 F10 — Motor de anotação Rust (4–6 semanas)

- Portar de KQuickImageEditor 0.7.0.1 apenas o usado pelo Spectacle:
  - `AnnotationDocument`: pilha de histórico, imagem base, transformações, crop, seleção, render para RGBA, save;
  - traços/ferramentas: Freehand, Highlighter, Line, Arrow, Rectangle, Ellipse, Blur (stack blur), Pixelate, Text (fonte, layout, edição inline), Number (stamp), Crop, Select;
  - opções por ferramenta, defaults (larguras 4/20/4/4/2/2, cores, forças 0,25, fontes, sombras), handles de seleção/crop, undo/redo, delete;
  - renderização: `tiny-skia`/`vello` + `cosmic-text`/`fontdue` ou backend wgpu; sombra, antialias e blur calibrados contra o oráculo C++; `coloradjustment` não é usado pelo Spectacle (fora do escopo).
- **Testes:** miniaturas de cada ferramenta/opção em 3 DPRs comparadas pixel/pixel (ou tolerância definida) com KQuickImageEditor; fuzz de crop/seleção/texto; verificação de que Undo/Redo reproduz o estado exato.

### 10.3 F11 — UI nativa Rust (5–7 semanas)

- Reconstruir com o framework escolhido: DialogPage (2 abas), CaptureOverlay (máscaras, seleção, 8 alças, lupa, size label, 3 barras, menus), ViewerPage (toolbar, editor, player), Settings (4 páginas), diálogos (arquivo, impressão, cor, fonte, sobre, bug, idioma), notificações, bandeja, Help/Export/Options/Modes menus.
- **Contrato de UI:** cada componente da matriz vira um componente Rust com ID de acessibilidade; snapshots visuais contra a casca QML (baseline da Trilha A) em claro/escuro, DPR 1×/1,5×/2×, LTR/RTL, `pt_BR`/`en`; testes de foco/teclado/AT-SPI.
- **Substituições de plataforma:** KIO → GIO/GVfs + xdg-desktop-portal (salvar/abrir); KGlobalAccel → D-Bus KGlobalAccel + portal GlobalShortcuts; KNotification → D-Bus; Klipper hints → MIME types equivalentes; impressão → portal/GTK print; Purpose → portal de compartilhamento; diálogos → xdg-desktop-portal; tema → tokens Breeze/KDE lidos do schema de cores.
- **Remoção:** apagar CXX-Qt, `qt-shim/`, QML, `.ui`, dependência de KQuickImageEditor. Confirmar com `ldd` que não há `libQt6*`, `libKF6*` nem KQuickImageEditor.

### 10.4 F12 — Auditoria, pacotes e cutover da Trilha B

- Matriz completa na UI nativa; auditoria de acessibilidade; performance (GPU/RAM); caos; empacotamento sem Qt; `2.1.0` ou `3.0.0` (decisão de versionamento com o usuário); rollback para o pacote da Trilha A.

### 10.5 Riscos específicos da Trilha B

| Risco | Mitigação |
|---|---|
| Overlay Wayland/layer-shell instável ou sem input region | Spike F9 obrigatório; manter overlay em crate Wayland dedicada; não iniciar sem PoC aprovada |
| Perda de fidelidade visual/semântica Kirigami/Breeze | Tokens e componentes próprios + snapshots; revisão de design; testes de acessibilidade |
| KIO/portal não cobrir locais remotos/KDE Purpose | Mapear cada fluxo; GIO/GVfs + portal; se algum fluxo for impossível, documentar exceção antes de aprovar |
| Port de anotação divergir em blur/fonte/antialias | Fixtures e tolerância por ferramenta; render backend dedicado |
| Trabalho duplicado (QML + UI nativa) | Só iniciar B após A; UI nativa reaproveita todo o núcleo Rust e os testes de contrato |
| Prazo | Entregas incrementais por tela, atrás de feature flag; possibilidade de parar em A |

---

## 11. Próximos passos práticos

1. **Validar este plano** e confirmar se o alvo é a Trilha A (recomendada) ou se a Trilha B (binário sem Qt) é requisito obrigatório.
2. Criar o repositório `spectacle-rs` e registrar os ADRs 0001–0013; importar a `MATRIZ-PARIDADE.md`.
3. Executar a F0:
   - congelar o snapshot 6.8.80 (tag `oracle-6.8.80`) e guardar os binários C++ de referência;
   - gerar as fixtures de baseline (CLI, D-Bus, config, screenshots, gravações) — ver seção 6.2;
   - rodar os 4 spikes (CXX-Qt + QML real; KWin ScreenShot3/2 via zbus; PipeWire + encoder; menu/overlay híbrido);
   - preparar ambiente com KWin compatível com ScreenShot3 (o KWin 6.8.4 local só tem ScreenShot2) e ambiente X11;
   - subir workspace + CI + `tests/fixtures/`.
4. Só então iniciar F1 (domínio + config + filename) e seguir a sequência de PRs da seção 5.3.

### Comandos úteis para começar (F0)

```bash
# 1) Referência C++ já extraída neste workspace
ls /home/next/Documentos/Sandbox/spectacle-master

# 2) Baseline local do binário C++
spectacle --version
spectacle --help > fixtures/spectacle-6.8.4-help.txt

# 3) Introspecção D-Bus do KWin e atalhos (somente leitura)
qdbus6 org.kde.KWin /org/kde/KWin/ScreenShot2 org.freedesktop.DBus.Introspectable.Introspect
qdbus6 org.kde.kglobalaccel /component/org_kde_spectacle_desktop org.kde.kglobalaccel.Component.shortcutNames
qdbus6 org.kde.Spectacle / org.freedesktop.DBus.Introspectable.Introspect  # com o Spectacle em execução

# 4) Toolchain local verificado
rustc --version   # 1.100.1 no ambiente analisado
cargo --version
```

---

## Apêndice A — Opções herdadas do Qt/KAboutData

Além das 23 opções da tabela 1.4, o `QCommandLineParser`/`KAboutData` adiciona: `-h/--help`, `--help-all`, `-v/--version`, `--author`, `--license`, `--desktopfile <nome>`. O binário Rust deve oferecer equivalentes (com `clap`) e manter os códigos de saída 0 para ajuda/versão.

## Apêndice B — Placeholders de filename (34)

`<d> <dd> <ddd> <dddd> <M> <MM> <MMM> <MMMM> <yy> <yyyy> <H> <HH> <h> <hh> <m> <mm> <s> <ss> <z> <zz> <zzz> <AP> <A> <ap> <a> <Ap> <aP> <t> <tt> <ttt> <tttt> <UnixTime> <title> <#>` (o `<#>` aceita repetição: `<##>`, `<###>`…; `/` cria subpasta; “Show More” revela os extras: `d, ddd, dddd, M, H, h, m, s, z, zz, zzz, AP, A, ap, a, aP, t, ttt, tttt, UnixTime`).

## Apêndice C — Glossário

- **Grab mode:** modo de captura de imagem (tela toda, monitor, janela, região…).
- **Shutter mode:** forma de disparo (imediato ou por clique).
- **Overlay:** janela(ns) fullscreen que cobrem as telas para selecionar a região.
- **DPR:** device pixel ratio (escala da tela).
- **Sub-geometry list:** lista de geometrias/DPR por tela embutida na imagem combinada.
- **KWin ScreenShot3/2:** interfaces D-Bus do compositor KWin para captura.
- **zkde_screencast_unstable_v1:** protocolo Wayland do KDE para streaming de tela/janela/região.
- **PipeWireRecord/KPipeWire:** componente KDE que captura e codifica streams PipeWire.
- **KQuickImageEditor:** biblioteca Qt Quick de edição/anotação usada pelo Spectacle.
- **CXX-Qt:** biblioteca para expor Rust como QObjects/QML em aplicações Qt.
- **KIO:** camada de I/O do KDE (arquivos locais/remotos, recentes, open-with).
- **KGlobalAccel:** serviço de atalhos globais do KDE.
- **SNI:** StatusNotifierItem (ícone de bandeja do Plasma).
- **KConfigXT/kcfg:** geração de classes de configuração a partir de XML (`spectacle.kcfg`).

## Apêndice D — Fontes consultadas

- Código-fonte: `spectacle-master/` (snapshot 6.8.80; 291 arquivos; ver seção 1.2).
- KQuickImageEditor 0.7.0.1: documentação da API em `api.kde.org` (AnnotationDocument, AnnotationTool, AnnotationViewport) e código-fonte da tag `v0.7.0.1` (usado para mapear ferramentas/opções/defaults).
- Documentação do Spectacle (Handbook em docs.kde.org; inclui descrições históricas de recursos).
- Artigos KDE/Planet KDE sobre OCR (2025) e KQuickImageEditor (2026).
- Verificações locais somente leitura: `spectacle --help` (6.8.4), `qdbus6` (KWin ScreenShot2, KGlobalAccel), `pacman -Q`, `rustc --version`, `tesseract --list-langs`.
