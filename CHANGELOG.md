# Changelog — SpecRust

## [3.2.0] — 2026-12-30

Release dos 6 lotes da fila 1 (`q1`–`q6`), com QA independente `GO` em 6/6 lotes:
11 commits de código dos 6 lotes + 1 merge do checkpoint WIP (12 commits locais
após `89ebbdf`).

### Adicionado

- **Setup de primeiro uso e instalação desktop (q1):** tela de setup compacta
  em viewports pequenos; primeiro uso fresco sem forçar usuário existente com
  `specrustrc`; captura/gravação/edição explícita preservada e retomada após o
  setup; instalação user-local de `.desktop`, ícone e serviço com escrita
  atômica, backup/rollback e escaping separado para `.desktop` vs `.service`;
  registro não destrutivo de atalhos (`register_missing_defaults`) e daemon
  `--dbus` sem janela que sobrevive ao fechamento da janela principal.
- **Posse persistente do clipboard (q2):** `ClipboardOwner` mantido vivo no
  estado do `SpecRustApp`, reutilizando a instância `arboard` em todas as
  cópias; helper oculto `--clipboard-serve` desanexado para processos curtos,
  com payload privado (diretório `0700`, arquivo `0600`, `create_new`),
  handshake stdout/stderr com timeout e reap do filho, `SetExtLinux::wait` e
  validação de uid efetivo via `/proc/self/status`; `-c/--copy-image`,
  `-C/--copy-path`, `-n/--nonotify` e `export_actions` propagados pela segunda
  instância via D-Bus sem matar o
  daemon nem criar autosave indevido em `-c`.
- **Destino de Salvar e Salvar como (q3):** `Salvar` sobrescreve
  atomicamente `current_image_path` quando suportado (sem gerar novo autosave);
  `Salvar como` roda o portal fora da thread da UI com retorno via callback,
  `current_folder` derivado de `lastImageSaveAsLocation` /
  `lastImageSaveLocation` / `imageSaveLocation`, `current_name` coerente,
  `WindowIdentifier` da janela pai, filtros para os 7 formatos suportados,
  normalização de extensão e persistência de `lastImageSaveLocation` e
  `lastImageSaveAsLocation`.
- **Identidade desktop (q4):** `Hint::DesktopEntry` e ícone absoluto seguro nas
  notificações; janela principal com `app_id`, título, ícone e
  `WindowDecorations::Server` (barra de título Breeze nativa) e
  `StartupWMClass` coerente com o desktop.

### Corrigido

- **Atalhos globais sobrescritos (q5):** `KGlobalAccel` configurado apenas na
  instância persistente e via `register_missing_defaults`, sem gravar defaults
  ativos sobre customizações do usuário; invocações one-shot (`--background`,
  `--quit`, `--new-instance`) não registram atalhos; `register_defaults`
  permanece opt-in para reset/probe.
- **CLI inválido encerrando a primária (q5):** erro de parse/resolução em
  `IpcEvent::Activation` e `-R <inválido>` retornam `Vec::new()` com log, nunca
  `AppCommand::Quit`; `--quit` explícito continua encerrando.
- **Dessincronização do estado de gravação (q5):** `AppActor` confirma
  `recording`/keepalive somente após `record::start_recording` bem-sucedido;
  falhas e early-returns fazem rollback, de modo que a próxima ação não vira
  `FinishRecording` e o keepalive não fica preso.

### Segurança

- **Temporários de OCR (q6):** PNG e texto passam a gravar em diretório privado
  `0700` do runtime/usuário com `create_new` `0600` (sem symlink), guard RAII,
  poda/rotação de arquivos antigos e reaper do `xdg-open`; nenhum arquivo
  `0644` retido em `/tmp` público.
- **`specrustrc` ilegível (q6):** `NotFound` continua sendo primeiro uso, mas
  outros erros de leitura são expostos via `config_load_error()`/UI e
  `save_settings`/`update_settings` retornam erro sem sobrescrever o arquivo;
  chaves desconhecidas e `[Annotations]` seguem preservados.
- **Escrita atômica de configuração (q6):** `atomic_write` usa nome único
  `pid+nanos+tentativa` com `O_EXCL`/`create_new` e `mode(0o600)` na criação,
  `sync_all`, `rename` e cleanup em erro.

### Notas

- Suíte completa em `scripts/test_all.sh`, `cargo fmt/clippy/test --workspace`
  e probe do AppImage validados neste ciclo; 11 commits de código dos 6 lotes +
  1 merge do checkpoint WIP, com QA independente `GO` em 6/6 lotes.
- Smoke visual em KDE físico e validação real com `kglobalacceld`/portal do
  usuário permanecem pendentes para o Yan; backlog de gravação/CLI
  multi-monitor permanece para ciclos futuros.

## [3.1.0] — 2026-12-29

### Adicionado

- **Overlay de recorte de região estilo Spectacle no app GPUI:** ao capturar
  região (`-r/--region`, botão "Região retangular", atalho/D-Bus ou
  `--record region`), o app fecha a janela principal, captura o workspace e
  abre overlays em tela cheia com a imagem congelada, máscara ao redor,
  retângulo com 8 alças, movimentação/redimensionamento por arraste, ajuste
  fino por setas (Shift = 1 px, Alt = redimensionar), confirmação por Enter ou
  duplo clique, cancelamento por Esc/botão direito e opção
  `useReleaseToCapture` (aceitar ao soltar). Usa `wlr-layer-shell` por saída
  no Wayland e janela fullscreen sem decoração no X11; a sessão é compartilhada
  entre as saídas para que Enter funcione mesmo quando o foco de teclado fica
  em outro monitor. Configurações ganharam toggles para aceitar ao soltar e
  máscara clara; seleção pode ser lembrada (`rememberSelectionRect`). Se o
  overlay não estiver disponível, mantém o fallback de recorte no visualizador.
- **Interface do overlay alinhada ao Spectacle/Breeze:** barras flutuantes
  com fundo `#232629` translúcido, borda sutil, cantos arredondados e ícones
  vetoriais próprios desenhados em Rust puro (sem tema externo), com dicas
  (tooltips). Após selecionar a região aparecem: barra de anotações acima da
  seleção (desfazer/refazer + selecionar, mão livre, marca-texto, linha, seta,
  retângulo, elipse, pixelado, desfoque, texto e número), barra contextual de
  opções anexada (Traço/Tamanho/Força/Número com passos −/+ e 5 cores; largura
  1–32 px, força 1–10, marcador 1–999) e barra finalizadora abaixo da seleção
  com `L×A`, **Capturar**, **Cancelar**, **Salvar** e **Copiar**. Seleção com
  borda fina 1 px e alças azuis arredondadas (somem com ferramenta ativa, como
  no original), máscara de 50% e ajuda centralizada "Clique e arraste…".
  Anotações ficam restritas ao recorte da seleção, com desfazer/refazer
  (`Ctrl+Z`/`Ctrl+Shift+Z`) e efeitos com força ajustável. Em telas pequenas
  (`viewport < 640×420`) as barras viram um painel compacto abaixo da seleção.
- **Refino visual Breeze no app inteiro:** paleta Breeze Dark real
  (`#202326` janela, `#292c30` barras/cartões, `#141618`/`#1b1e20` palco,
  destaque `#3daee9`, positivo `#6cc070`, negativo `#da4453`), cabeçalho com
  versão em pílula e backend legível, rodapé com indicador de status. A tela
  inicial ganhou cartões com ícones vetoriais para **Capturar** (Região
  retangular, Tela inteira, Capturar no modo atual) e **Gravar** (tela, região,
  janela), além de Configurações/Sair. O visualizador foi reorganizado: barra
  superior com ações vetoriais (Salvar, Salvar como, Copiar imagem, Copiar
  caminho, OCR, Fechar), barra lateral vertical de ferramentas (Selecionar,
  Cortar, Mão livre, Marca-texto, Linha, Seta, Retângulo, Elipse, Pixelado,
  Desfoque, Texto, Número) com Desfazer/Refazer, rodapé contextual de opções
  (Traço/Tamanho/Força/Número com passos `−`/`+` e 5 cores) e aplicação real
  das opções de cor, largura, intensidade de blur/pixelado e tamanho de texto
  nas anotações. O overlay ganhou sombras suaves, atraso nas dicas e ocultação
  das barras enquanto arrasta.
- **Probe E2E `scripts/qa/gpui_region_probe.sh`:** KWin virtual com
  `org_kde_kwin_fake_input` injeta arraste/Enter/Esc reais em 2 saídas DPR 1.5
  (crop 200x120 na Virtual-1 conferido pixel a pixel contra a captura de
  referência), valida cancelamento sem salvar e confere o visual do overlay em
  1 saída DPR 1.5 (máscara ~0.5x, seleção preservada 1.0x, borda azul e barra
  de edição visível). Também seleciona sem Enter, clica em Texto, cor Azul e
  quatro vezes em `+` (largura 8), insere texto, desfaz/refaz, desenha seta e
  mão livre e salva direto pelo botão Salvar da barra, conferindo por difusão
  de pixels que a anotação entrou no PNG final. `gpui_x11_probe.sh` ganhou
  recorte interativo real com `xdotool`.
- **Probe E2E `scripts/qa/gpui_region_record_probe.sh`:** valida a gravação de
  região pelo overlay em KWin virtual: botão vermelho **Gravar**, janela
  principal oculta durante a captura (captura externa idêntica ao fundo
  estático), WebM VP9 200x120 com duração válida, parada via segunda
  instância/D-Bus e reabertura da janela principal após salvar.

### Corrigido

- **Gravação de região/tela no app GPUI:** o overlay de gravação agora exibe a
  barra finalizadora com **Gravar**/**Cancelar** (sem ferramentas de anotação,
  e ignorando `useReleaseToCapture` para não iniciar gravação por acidente);
  a janela principal fica oculta durante a gravação para não ser capturada no
  vídeo; a entidade do app permanece viva sem janela (`ServiceHandle`, bandeja,
  D-Bus e `RecordingHandle` preservados); o estado de gravação é sincronizado
  com o `AppActor` para que atalho global, bandeja e segunda instância alternem
  corretamente para **FinishRecording**; fechar a janela ou sair com gravação
  ativa finaliza o arquivo antes de encerrar; após parar, o app reabre a janela
  principal e exibe o status/arquivo salvo. O cabeçalho ganhou indicador
  vermelho **Gravando** com botão **Parar gravação**, e gravar região não
  dispara mais `autoSaveImage`/cópia de captura de tela. Teste unitário cobre a
  sincronização do `AppActor`.
- **Backends Wayland/X11 do GPUI habilitados:** `gpui_platform` passou a ser
  compilado com as features `wayland` e `x11`; sem elas o app subia sempre em
  modo headless e nenhuma janela/overlay aparecia no desktop real. O
  encerramento agora usa `QuitMode::Explicit` para permitir fechar a janela
  principal durante a seleção de região e reabri-la depois, com
  `on_window_should_close` encerrando o app em fechamentos normais. O
  AppImage passou a embutir `libxkbcommon.so.0`/`libxkbcommon-x11.so.0` (agora
  linkadas pelo backend gráfico) e o CI instala `libxkbcommon-dev`,
  `libxkbcommon-x11-dev` e `libfontconfig1-dev` antes do build.

## [3.0.0] — 2026-12-28

Release final da migração completa para **Rust puro + GPUI** (GPUI 0.3 /
`wgpu`), sem Qt/KF6/QML/Kirigami/CXX-Qt/C++/CMake. O app cobre captura
KWin ScreenShot3/2 e X11, OCR Tesseract, editor completo (texto/número,
mão livre, desfoque, pixelado, recorte), gravação de tela/região/janela com
áudio via PipeWire/PulseAudio, D-Bus/instância única, atalhos KGlobalAccel,
bandeja StatusNotifierItem, Salvar como por portal e configurações completas.
`crates/specrust-qt`, `vendor/qt-build-utils`, harnesses C++/QML e scripts de
empacotamento Qt foram removidos; o QA em desktop físico segue bloqueado neste
ambiente (`fixtures/qa/f9-hardware-blocked.log`) e o ambiente virtual cobre
KWin 6.8.80/ScreenShot3, X11 e PipeWire/áudio.

### Adicionado

- **Texto e número nas anotações do app GPUI:** `annotate.rs` ganhou
  `draw_text`/`measure_text` (cosmic-text + fontes do sistema, antialias,
  multilinha) e `draw_number_marker` (círculo vermelho com número branco
  centralizado); o visualizador tem ferramentas Texto (entrada via
  `kdialog`/`zenity` ou `SPECRUST_ANNOTATION_TEXT`) e Número (marcadores
  sequenciais), com testes unitários de pixels.
- **Editor de atalhos e preferências restantes no app GPUI:** Configurações
  lista os 10 atalhos globais (`specrust_ipc::ShortcutEditor`), permite editar
  via diálogo, restaurar padrões e aplicar no `KGlobalAccel`; também ficaram
  editáveis local/template de imagem e vídeo e a qualidade de compressão
  (ciclo 60–100), persistindo em `specrustrc`.

- **Gravação de janela no app GPUI:** `RecordingMode::Window` usa
  `KWinWindowInfoClient::queryWindowInfo` (seleção interativa) +
  `zkde_screencast_unstable_v1` (`stream_window` por uuid) e captura os quadros
  BGRA/BGRx pelo PipeWire (crate `pipewire`, sem KPipeWire C++), com throttle de
  fps e escrita em FFmpeg; áudio sistema/microfone segue via `pulse`. A GUI
  ganhou botão "Gravar janela", o menu da bandeja inclui "Gravar janela" e
  `--record window` funciona (modo background segue não suportado). Probe
  `scripts/qa/gpui_window_record_probe.sh` valida em KWin 6.8.80 virtual +
  weston-simple-shm + PipeWire: WebM VP9+Opus 480x300 48 kHz stereo com tom de
  440 Hz (RMS conferido); AppImage passa a embutir `libpipewire-0.3.so.0` e os
  workflows instalam `libpipewire-0.3-dev`/`clang`/`libclang-dev`.

- **Bandeja StatusNotifierItem no app GPUI:** novo `tray.rs` via `ksni`
  (sem KStatusNotifierItem/Qt) com ícone ARGB do logo (`specrust`), título
  dinâmico ("SpecRust — Gravando" durante gravação), tooltip e menu (capturar
  tela/região/janela ativa, gravar tela/região, parar gravação, abrir e sair)
  ligado à mesma `EventQueue` IPC do app; `Activate` abre o diálogo e os itens
  de gravação usam o `AppActor`. Probe `scripts/qa/gpui_tray_probe.sh` valida em
  `dbus-run-session`: bus `org.kde.StatusNotifierItem-<pid>-N`, propriedades
  `Title`/`IconName` e `Activate` gerando `OpenDialog`.
- **Salvar como, copiar caminho e atraso no app GPUI:** novo `dialogs.rs` usa
  `org.freedesktop.portal.FileChooser` via `ashpd` (sem QFileDialog) para
  "Salvar como…" com filtros de imagem e fallback de erro limpo sem portal;
  `current_image_path` alimenta o botão "Copiar caminho" (imagem aberta/salva
  ou captura com autosave/explícita) e o nome sugerido no diálogo. O atraso
  configurável (`captureDelay`, 0–10 s) passou a agendar as capturas da GUI com
  contagem no rodapé e é editável em Configurações; botões do visualizador
  foram compactados (Salvar, Salvar como…, Copiar imagem, Copiar caminho, OCR,
  Fechar).

- **Ferramentas de anotação restantes no app GPUI:** `annotate.rs` ganhou mão
  livre (`draw_polyline`), desfoque de caixa separável (`blur_region`, raio 8) e
  pixelado por blocos (`pixelate_region`, bloco 12), com testes unitários de
  pixels preservando o exterior da região editada; o visualizador ganhou as
  três ferramentas na barra (com prévia do traço livre) e desfazer reaproveita
  o histórico existente. Texto/número continuam pendentes.
- **Gravação de região no app GPUI:** `RecordConfig.crop` recorta cada quadro do
  workspace (KWin ScreenShot3/XCB) antes do FFmpeg, mantendo dimensões fixas
  (redimensiona se necessário); `--record region` e o botão "Gravar região"
  capturam a tela, abrem o recorte interativo e iniciam a gravação da área
  escolhida; `--region x,y,w,h` no probe. `scripts/qa/gpui_record_probe.sh`
  valida também VP9 200x120 a partir do workspace 960x300.
- **D-Bus, instância única e atalhos globais no app GPUI:** `main.rs` integra
  `specrust_ipc::start_unique_service` (org.specrust.SpecRust em `/` e
  `KDBusService`/`Application` em `/MainApplication`) e `specrust_app::AppActor`;
  segunda instância encaminha argumentos via `org.kde.KDBusService.CommandLine`
  e sai; eventos viram capturas/gravações/diálogos no app (incluindo
  `FullScreen`, `OpenWithoutScreenshot` e `--dbus`), com sinais
  `ScreenshotTaken`/`RecordingTaken`/`Failed` e registro de atalhos via
  `KGlobalAccel` (`SPECRUST_MAIN_NO_KGLOBALACCEL` desliga). Probe
  `scripts/qa/gpui_dbus_probe.sh` valida em `dbus-run-session` headless:
  registro primário, `FullScreen` D-Bus exibindo captura, encaminhamento de
  segunda instância com `--background -f -o` salvando PNG 320x200 na primária e
  `OpenWithoutScreenshot`.

- **Migração para Rust puro + GPUI (em andamento):** novo crate `specrust-gpui`
  (GPUI 0.3 + `gpui_platform`, toolchain nightly fixada) com CLI reaproveitando
  `specrust-cli`, config `specrustrc`, i18n gettext `.mo` em Rust puro, captura
  KWin/XCB/fake sem Qt, exportação local (PNG/JPEG/WebP) e janela GPUI
  (lançamento/visualizador/configurações).
- **Captura Wayland pura via `wl_output`/`xdg-output`:** enumeração de saídas
  (nome, posição lógica, tamanho lógico e DPR fracionário) sem Qt; probe
  `scripts/qa/gpui_kwin_probe.sh` valida E2E com KWin 6.8.80 virtual
  (ScreenShot3 real, 2 saídas, DPR 1.5, workspace 960x300, tela atual 480x300,
  AllScreensScaled 640x200 e visualizador GPUI headless); probe X11
  (`scripts/qa/gpui_x11_probe.sh`) valida Xorg dummy 2 monitores com DPR 1.5 e
  captura XCB 800x600. O QA em desktop físico segue bloqueado sem GPU/display/áudio
  físicos (`fixtures/qa/f9-hardware-blocked.log`).
- **OCR no app GPUI via Tesseract CLI:** `ocr.rs` detecta o binário/tessdata e
  idiomas com `specrust-ocr` (validação/fallback, até 4 idiomas), reconhece a
  captura ou imagem aberta em segundo plano e exibe o texto no visualizador;
  botão copia para a área de transferência via `arboard` (X11/Wayland
  data-control). Teste de integração reconhece `HELLO WORLD` do fixture
  `crates/specrust-gpui/tests/fixtures/ocr_hello.png`.
- **Editor de anotações e recorte no app GPUI:** novo módulo puro `annotate.rs`
  (retângulo, elipse, linha, seta, marca-texto semitransparente, recorte com
  limites, antialias e composição alfa) integrado ao visualizador com barra de
  ferramentas, arraste na imagem com pré-visualização e desfazer (20 níveis);
  salvar/OCR usam a imagem editada e o OCR é limpo ao editar.
- **Configurações editáveis e região no app GPUI:** página de configurações
  passa a alternar modo de captura, formato preferido, salvar automaticamente,
  fechar após OCR, ponteiro/decorações/sombra, sair após salvar e idiomas OCR
  (chips com os idiomas do Tesseract, até 4), persistindo em `specrustrc` via
  `specrust-config`. O modo "Região retangular" (botão no lançamento e
  `--region`) captura a tela e abre o recorte interativo no visualizador.
- **Clipboard de imagem, notificações e fluxo OCR:** `Copiar imagem` usa
  `arboard` (X11/Wayland data-control + PNG) e o OCR copia o texto
  automaticamente, notifica via `notify-rust` e pode abrir o texto em editor
  externo (`xdg-open`); salvar/copiar respeitam `quitAfterSaveCopyExport` e
  `closeAfterOcr`. O visualizador registra `SPECRUST_MAIN_CAPTURE_RESULT ...
  viewer=true` para probes E2E.
- **Gravação de tela no app GPUI (Rust puro + FFmpeg):** novo `record.rs` com
  `FrameGrabber` mantendo o backend KWin ScreenShot3/XCB conectado e alimentando
  o FFmpeg via stdin `rawvideo` RGBA; formatos WebM VP9/Opus, MP4 H264/AAC, GIF
  e WebP animado; áudio do sistema (`<sink>.monitor`) e microfone via `pactl` +
  entrada `pulse` do FFmpeg (com `-shortest`). A GUI ganhou botão
  Gravar/Parar, configurações de formato/áudio/ponteiro e `--record screen`
  abre a janela já gravando; gravação em segundo plano e modos janela/região
  retornam erro explícito. Probe `scripts/qa/gpui_record_probe.sh` valida em
  KWin 6.8.80 virtual (2 saídas, DPR 1.5, ScreenShot3 real) + PipeWire virtual:
  VP9+Opus 960x300/48kHz stereo com áudio do sistema (tom 440 Hz) e microfone
  (tom 880 Hz, RMS/peak conferidos), MP4 H264 e GIF.
- **Resolução de CLI/plano no app GPUI:** `main.rs` passa a usar
  `specrust_cli::resolve_with_paths`/`export_actions` (mesma precedência de
  modos, atraso `-d`, ponteiro/decorações/sombra, `-c/--copy-image`,
  `-C/--copy-path`, `--no-notify`, avisos e fallback de backend); gravação e
  modo D-Bus retornam erro explícito enquanto não portados. Ações automáticas
  de salvar/copiar também valem para a captura inicial da GUI.
- **AppImage do app Rust puro + GPUI:** novos `packaging/build_appimage_gpui.sh`
  (binário renomeado para `specrust`, desktop GPUI sem D-Bus/Qt, ícone,
  locales `.mo`, `tessdata` eng/por e AppRun com `TESSDATA_PREFIX`) e
  `scripts/release/appimage_gpui_probe.sh` (versão, conteúdo extraído, captura
  fake `--background` e visualizador headless). A publicação da release 3.0.0
  com esse AppImage permanece condicionada à paridade final (gravação de vídeo).

## [3.0.0-alpha.3] — 2026-12-28

Migração concluída para **Rust puro + GPUI**: removidos `crates/specrust-qt`,
`vendor/qt-build-utils`, C++/QML/CMake/harnesses legados, scripts/probes Qt e
empacotamento Qt; workspace agora contém apenas crates Rust puros. Novos
recursos desde a alpha.2: anotações de texto (cosmic-text + fontes do sistema)
e número, editor de atalhos globais (`KGlobalAccel`), edição de local/templates
de imagem e vídeo e qualidade de compressão, além de README, licenças e CI
atualizados para o app GPUI.

## [3.0.0-alpha.2] — 2026-12-28

Segunda pré-release do app **Rust puro + GPUI** (`specrust-3.0.0-alpha.2-x86_64.AppImage`,
com `libpipewire-0.3` embutida no AppDir). Desde a alpha.1: gravação de região e
de **janela** (zkde_screencast + PipeWire + FFmpeg, VP9/Opus com áudio),
D-Bus/instância única/atalhos, bandeja StatusNotifierItem, Salvar como via
xdg-desktop-portal, copiar caminho, atraso configurável, mão livre/desfoque/
pixelado no editor e correções de build/pacote.

## [3.0.0-alpha.1] — 2026-12-28

Primeira pré-release pública do app **Rust puro + GPUI** (sem Qt/C++/CMake):
AppImage `specrust-3.0.0-alpha.1-x86_64.AppImage` com dados OCR `eng`/`por`,
`.sha256`, `SHA256SUMS` e SBOM CycloneDX publicados pelo workflow
`.github/workflows/release.yml`. Inclui captura KWin ScreenShot3/XCB,
visualizador com anotações/recorte/desfazer, região, OCR Tesseract, clipboard,
notificações, configurações e gravação VP9/Opus + MP4/GIF/WebP com áudio
(sistema/microfone). O QA em desktop físico segue bloqueado pelo ambiente
(`fixtures/qa/f9-hardware-blocked.log`); gravação de janela/região, D-Bus,
bandeja, atalhos globais e impressão/QR/Purpose ficam para as próximas etapas.

## [3.0.0-qt-legacy] — 2026-12-28 (base Spectacle 6.8.80, não publicado)

### Corrigido

- **Probes de QA sob carga:** os probes de D-Bus/KWin/gravação (`cap_probe.sh`, `kwin_live_probe.sh`, `qa_env_probe.sh`) passaram a aguardar prontidão e estados reais (`SPECRUST_MAIN_READY`, `RECORDING_EVENT recording started`, primeiro frame do diálogo) em vez de `sleep` fixos, e o cleanup do `kwin_wayland` mata o processo filho antes do subshell; elimina falhas intermitentes em host carregado.
- **Harness OCR sob contenção de CPU:** os testes `preferences_cancel_while_processing_resumes_sync` e `ocr_fake_success_flow` liam `QClipboard` sem esperar o metacall enfileirado que grava o texto (`setClipboardMimeDataAsync`), o que falhava de forma intermitente no runner do CI (17/18 no job `probes`). O predicado do `waitUntil` agora inclui o texto do clipboard; validado com 8/8 execuções sob `taskset` + carga de CPU.
- **OCR/teardown (double-free intermitente):** o worker Tesseract podia estar
  carregando modelos quando o processo chamava `exit()`; os singletons globais
  do Tesseract (`DawgCache`/`ObjectCache`, `GlobalParams`) eram então
  destruídos em paralelo ao worker, causando corrupção de heap (`double free or
  corruption`, `free(): double free detected in tcache 2`) de forma
  intermitente (até 96% em execuções consecutivas do harness de modelos).
  Agora os singletons são criados na thread principal antes de iniciar o
  worker, um `atexit` faz `join` no worker antes dos destrutores estáticos e
  `specrust_qt_main_shutdown()` também encerra o OCR. Validado com 40/40
  execuções de `ModelsHarness` e na suíte `qt` completa (OCR 63/0).

### Adicionado

- **Runner único de testes** `scripts/test_all.sh` com grupos `unit`, `qt`,
  `cli`, `scripts`, `kwin`, `packaging`, `repro`, `appimage` e `release`;
  logs por caso em `fixtures/qa/test-all/` e resumo `PASS/FAIL/SKIP`.
- **Job `probes` no CI** (container Arch): executa os grupos `qt`, `cli` e
  `scripts` (harnesses QML/offscreen, CLI/D-Bus, mocks ScreenShot3/2, XCB em
  Xvfb e Weston).
- `docs/CPP-GLUE.md` documentando a fronteira C++/Rust restante.

### Mudado

- **Rebrand completo para SpecRust** (antes Spectacle Rust): crates
  `specrust-*`, binário `specrust`, app ID/desktop/ícones/D-Bus/Flatpak
  `org.specrust.SpecRust`, arquivo de configuração `specrustrc`, variáveis
  `SPECRUST_*`, módulo QML `org.specrust.private`, símbolos `specrust_qt_*` e
  singleton QML `SpecRustCore`. A CLI mantém as opções da base KDE Spectacle
  6.8.80; a compatibilidade drop-in com D-Bus/config do Spectacle foi removida
  e o pacote Arch `specrust` passou a coexistir com o pacote C++ `spectacle`.
- Release 3.0.0 sem Flatpak: instaláveis AppImage, tarball genérico, `.deb`,
  pacote Arch, SBOM CycloneDX e checksums SHA-256.
- C++ reorganizado em `crates/specrust-qt/cpp/` (cola Qt/KDE e harnesses de
  teste), com `build.rs` e bridges atualizados.
- Migração C++ → Rust continuada com a ponte `qt_ffi` (`src/qt_ffi.rs` +
  thunks mínimos `cpp/qt_ffi.cpp`): removidos `qlocale_shim.cpp/.h` e
  `screens_shim.cpp/.h`; formatação localizada de datas, nomes de idiomas,
  parse/união das telas, `recording_screens_json`, `config_path`, log de
  captura e `qr_message_text` (escape HTML + links, com testes unitários)
  agora vivem em Rust.
- `scripts/test_all.sh` imprime o detalhe dos checks que falham (`exit`,
  últimas linhas do log ou log da checagem) no resumo e no log do CI.
- Scripts reorganizados em `scripts/qa/` (probes de comportamento) e
  `scripts/release/` (empacotamento, reproducibilidade, Flatpak, AppImage e
  cutover/rollback).

## [2.1.0] — 2026-12-27 (base Spectacle 6.8.80)

### Adicionado

- **AppImage autocontido** (`specrust-2.1.0-x86_64.AppImage`) com Qt 6, KF6,
  QML/Kirigami, KPipeWire, KQuickImageEditor, Tesseract e dados de OCR `eng`/`por`;
  publicado no GitHub Release com checksum SHA-256.
- **Logo do projeto** (`assets/logo.png`) aplicado aos ícones do aplicativo
  (16–1024 px) e ao README.
- **QA virtual reproduzível** (`scripts/qa/qa_env_setup.sh` e
  `scripts/qa/qa_env_probe.sh`): KWin 6.8.80+ compilado com ScreenShot3 real,
  2 saídas Wayland em DPR fracionário 1.5, overlay de região multi-tela, áudio
  real via PipeWire (system audio e microfone) e X11 com 2 monitores RandR e DPR
  1.5. Log em `fixtures/qa/qa-env-probe.log`.
- **ScreenShot3 validado ao vivo**: captura e gravação E2E em KWin master
  (`backend=kwin-screenshot3 version=ScreenShot3`), com fallback ScreenShot2
  mantido para KWin 6.8.x. O log de plataforma agora informa `kwin_backend`.
- Novos scripts de QA e empacotamento: `scripts/release/appimage_probe.sh`,
  `scripts/qa/qa_env_setup.sh`, `scripts/qa/qa_env_probe.sh` e
  `packaging/build_appimage.sh`.
- CI/release passam a gerar e anexar o AppImage; `scripts/release/package_probe.sh`
  exporta o pacote Arch para o artefato.

### Corrigido e melhorado

- Encerramento limpo das janelas de captura no teardown QML/QSG (corrige crash
  intermitente com múltiplos overlays).
- Build portável para Flatpak (`/app`) e detecção de headers/bibliotecas Qt/KF6;
  `lld` no container Arch para link dos initializers CXX-Qt.
- Pacote Arch com epoch `2`, `provides/conflicts/replaces` de `specrust` e
  asset renomeado (`:` → `_`) para compatibilidade com o GitHub.
- Repositório organizado: documentação de migração/status removida, README
  reescrito para usuários e instaladores, licença do workspace alinhada a
  GPL-2.0-or-later.

## [2.0.0] — 2026-12-27 (base Spectacle 6.8.80)

- Primeira versão estável em Rust + QML/CXX-Qt com paridade funcional com o
  KDE Spectacle 6.8.80: captura KWin ScreenShot3/2 e XCB, anotações, OCR,
  exportação/compartilhamento/impressão, gravação PipeWire/FFmpeg com áudio,
  CLI, D-Bus, atalhos globais, configurações, 58 idiomas, empacotamento Arch,
  Debian, tarball, Flatpak e build reproduzível.
