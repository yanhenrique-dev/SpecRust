<p align="center">
  <img src="assets/logo.png" width="160" alt="Logo do SpecRust">
</p>

<h1 align="center">SpecRust</h1>

<p align="center">
  Captura de tela e gravação de tela para KDE Plasma (Wayland) e X11,<br>
  escrito em Rust puro com interface GPUI — sem Qt, C++ ou CMake.
</p>

<p align="center">
  <a href="https://github.com/yanhenrique-dev/SpecRust/actions/workflows/ci.yml"><img src="https://github.com/yanhenrique-dev/SpecRust/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/yanhenrique-dev/SpecRust/releases/latest"><img src="https://img.shields.io/github/v/release/yanhenrique-dev/SpecRust" alt="Última release"></a>
  <img src="https://img.shields.io/badge/licen%C3%A7a-GPL--2.0--or--later-blue.svg" alt="GPL-2.0-or-later">
</p>

## Sobre

**SpecRust** é um utilitário de captura e gravação de tela para KDE Plasma
(Wayland) e X11, derivado do [KDE Spectacle](https://apps.kde.org/spectacle/)
(base 6.8.80). Mantém as opções da CLI e o fluxo do Spectacle com identidade
própria: app ID/D-Bus `org.specrust.SpecRust`, binário `specrust`, config
`specrustrc` e variáveis `SPECRUST_*`. Por ser um rebrand completo, convive
com o pacote C++ `spectacle`.

O aplicativo é 100% Rust puro (`crates/specrust-gpui`) com UI **GPUI 0.3**
(`wgpu`/Vulkan). Não há Qt, KF6, QML, Kirigami, CXX-Qt, C++ nem CMake no
projeto: bibliotecas nativas do sistema entram por crates Rust (PipeWire,
arboard, ksni, zbus, ashpd) ou subprocessos (FFmpeg, Tesseract, `pactl`,
`xdg-open`).

## Recursos

- **Captura** em KWin ScreenShot3 (fallback ScreenShot2) e XCB: tela
  inteira/workspace, tela atual, janela ativa, janela sob o cursor, região
  retangular, com atraso configurável (0–10 s), ponteiro, decorações e sombra;
  enumeração Wayland de saídas via `wl_output`/`xdg-output` com DPR fracionário.
- **Seleção de região estilo Spectacle**: overlay em tela cheia com a captura
  congelada, máscara de 50% (escura ou clara), borda fina e alças azuis estilo
  Breeze, arraste para criar/mover/redimensionar, setas para ajuste fino,
  Enter/duplo clique para capturar, Esc/botão direito para cancelar e opção de
  aceitar ao soltar o botão do mouse (`useReleaseToCapture`). Assim que a
  região é selecionada, sem precisar de Enter, aparecem as barras flutuantes
  no estilo do Spectacle original: barra de anotações acima da seleção (com
  ícones vetoriais Breeze, dicas e desfazer/refazer), barra contextual de
  opções anexada (Traço/Tamanho/Força/Número com passos −/+ e paleta de 5
  cores) e barra finalizadora abaixo da seleção com tamanho, **Capturar**,
  **Cancelar**, **Salvar** e **Copiar**. As ferramentas são selecionar região,
  mão livre, marca-texto, linha, seta, retângulo, elipse, pixelado, desfoque,
  texto e número; as anotações são recortadas à seleção e seguem para o
  visualizador/arquivo final. As barras têm sombra suave, dicas com pequeno
  atraso e se ocultam enquanto o mouse está arrastando, como no Spectacle. Em modo de gravação (`--record region` ou botão
  "Gravar região") a barra finalizadora mostra **Gravar** (ícone vermelho) e
  **Cancelar**. Em telas pequenas (`viewport < 640×420`) as barras se
  reorganizam em um painel compacto abaixo da seleção. No X11 cobre o workspace
  inteiro; no Wayland usa `wlr-layer-shell` por saída (uma janela em cada
  monitor). Se o compositor não suportar o overlay, cai para o recorte no
  visualizador.
- **Visualizador/editor estilo Breeze/Spectacle**: barra superior com
  informações da imagem e ações vetoriais (Salvar, Salvar como, Copiar imagem,
  Copiar caminho, OCR e Fechar), barra lateral de ferramentas com ícones e
  dicas (selecionar, cortar, mão livre, marca-texto, linha, seta, retângulo,
  elipse, pixelado, desfoque, texto e número) e rodapé contextual de opções
  (Traço/Tamanho/Força/Número com `−`/`+` e paleta de 5 cores). Desfazer e
  refazer (20 níveis cada) na barra lateral; recorte interativo, texto com
  fontes do sistema via cosmic-text (entrada por `kdialog`/`zenity`) e
  marcadores numerados sequenciais. A tela inicial usa cartões no mesmo tema
  para capturar (região, tela inteira ou modo atual) e gravar (tela, região ou
  janela).
- **OCR** com Tesseract CLI/`specrust-ocr`: detecção de `tessdata`/idiomas,
  fallback e limite de 4 idiomas, cópia automática do texto, notificação e
  abertura em editor.
- **Exportação**: salvar no local/template configurados, **Salvar como…** via
  `org.freedesktop.portal.FileChooser` (`ashpd`), copiar imagem, copiar
  caminho, formatos PNG/JPEG/WebP/GIF/BMP/TIFF/ICO.
- **Gravação** com FFmpeg (WebM VP9/Opus, MP4 H.264/AAC, GIF, WebP animado):
  tela/workspace (ScreenShot3/XCB em ciclo), região (seleção no overlay com
  botão **Gravar**) e janela (`queryWindowInfo` + `zkde_screencast` +
  PipeWire), com áudio do sistema (`<sink>.monitor`) e microfone via
  PulseAudio/PipeWire. Durante a gravação a janela do app fica oculta para não
  aparecer no vídeo; para parar use o atalho global, a bandeja ("Parar
  gravação"), o botão no cabeçalho ao reabrir a janela ou uma segunda instância
  do app. Fechar/sair com gravação ativa finaliza o arquivo antes de encerrar.
- **Desktop**: instância única/D-Bus (`org.kde.KDBusService.CommandLine`,
  métodos `org.specrust.SpecRust` e sinais), atalhos globais `KGlobalAccel`,
  bandeja `StatusNotifierItem` (`ksni`), notificações `notify-rust`, clipboard
  `arboard` e configurações persistentes em `specrustrc` (modos, formatos,
  atraso, local/templates, qualidade, áudio, OCR e editor de atalhos globais).
- **i18n** gettext `.mo` em Rust puro + catálogos em `packaging/locales/`.

## Instalação

A release pública atual é a **v3.2.0** (`Latest`): AppImage do app Rust puro +
GPUI, com overlay de região estilo Spectacle (edição inline e gravação de
região), visualizador/tela inicial no tema Breeze com barra nativa, clipboard
persistente, Salvar/Salvar como no local desejado, atalhos e IPC seguros,
temporários OCR isolados, dados OCR `eng`/`por` e `libpipewire-0.3`/
`libxkbcommon` embutidos.

### AppImage

Baixe `specrust-3.2.0-x86_64.AppImage` em
[Releases](https://github.com/yanhenrique-dev/SpecRust/releases/latest):

```bash
chmod +x specrust-3.2.0-x86_64.AppImage
./specrust-3.2.0-x86_64.AppImage
```

Em sistemas sem FUSE 2 use
`APPIMAGE_EXTRACT_AND_RUN=1 ./specrust-3.2.0-x86_64.AppImage`.
Requisitos de runtime: desktop Linux com Vulkan/EGL, Wayland/X11, fontconfig
e fontes do sistema; para gravar vídeo com áudio, PipeWire/PulseAudio em
execução; Tesseract do sistema ou os dados embutidos `eng`/`por`.

### Gerar o AppImage localmente

```bash
cargo build --release -p specrust-gpui --bin specrust-gpui
SPECRUST_APPIMAGE_VERSION=3.2.0 \
  scripts/release/appimage_gpui_probe.sh target/dist target/release/specrust-gpui
```

O script gera `target/dist/specrust-<versão>-x86_64.AppImage` e `.sha256`,
extrai/valida o conteúdo (desktop GPUI, ícone, locales, tessdata, AppRun,
`libpipewire-0.3`, `libxkbcommon`), testa `--version`/`--help`, captura fake
`--background` e visualizador GPUI headless.

## Uso

```bash
specrust --help                       # opções da CLI
specrust -f -o captura.png            # captura janela inteira em background
specrust --background -m              # tela atual (autosave)
specrust -E imagem.png                # abre imagem no visualizador
specrust --record screen              # abre a janela já gravando a tela
specrust --record region              # seleciona região e grava
specrust --record window              # seleciona janela (KWin) e grava
specrust --dbus                       # instância primária D-Bus/bandeja
```

Sem `--background`, os modos abrem a janela GPUI (lançamento/visualizador).
`--new-instance` ignora a instância única/D-Bus.

## Compilação

Requer Rust nightly fixado em `rust-toolchain.toml` (`nightly-2026-12-16`,
componentes `rustfmt`/`clippy`). Em Arch:

```bash
scripts/arch_deps.sh          # deps de build/QA (Rust, PipeWire, FFmpeg, Tesseract, Xorg, Weston)
cargo build -p specrust-gpui --bin specrust-gpui
cargo test --workspace --all-targets
```

Deps de build adicionais (Ubuntu): `pkg-config libpipewire-0.3-dev
libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev clang libclang-dev`
(pipewire-sys usa bindgen). Runtime de QA/testes: `ffmpeg ffprobe
pactl pipewire pipewire-pulse wireplumber tesseract kdialog/zenity
xdg-desktop-portal(-kde) weston-simple-shm xdotool wayland-scanner gcc`.

## QA e empacotamento

```bash
scripts/test_all.sh              # grupos unit,gpui
scripts/test_all.sh --groups gpui
scripts/test_all.sh --list
```

O runner grava logs em `fixtures/qa/test-all/` e imprime `PASS/FAIL/SKIP`;
`test_all=ok` exige zero falhas. `unit` roda `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings` e `cargo test
--workspace --all-targets`. `gpui` roda os probes E2E:

| Script | O que valida |
|---|---|
| `scripts/qa/gpui_smoke.sh` | CLI/versão/ajuda, captura fake `--background`, janela GPUI headless. |
| `scripts/qa/gpui_kwin_probe.sh` | KWin 6.8.80 virtual com ScreenShot3 real, 2 saídas, DPR 1.5: workspace 960x300, tela atual 480x300, `--scaled` 640x200 e visualizador. |
| `scripts/qa/gpui_region_probe.sh` | Overlay de região em KWin virtual: arraste/Enter/Esc reais via `org_kde_kwin_fake_input` em 2 saídas DPR 1.5 (crop 200x120 na Virtual-1 conferido pixel a pixel), cancelamento, visual do overlay em 1 saída (máscara/borda azul/seleção preservada/barra visível) e edição inline sem Enter (ferramentas texto/seta/mão livre, cor Azul, largura 8 pelo passo +, desfazer/refazer e Salvar direto pela barra, conferindo os pixels anotados no PNG final). |
| `scripts/qa/gpui_region_record_probe.sh` | Gravação de região pelo overlay em KWin virtual: barra finalizadora com botão vermelho **Gravar**, janela principal oculta durante a captura (tela idêntica ao fundo estático), WebM VP9 200x120 válido, finalização por segunda instância/D-Bus e reabertura da janela principal após salvar. |
| `scripts/qa/gpui_x11_probe.sh` | Xorg dummy com 2 monitores RandR e DPR 1.5, captura XCB 800x600, visualizador e overlay de região com arraste/Enter reais via `xdotool`. |
| `scripts/qa/gpui_record_probe.sh` | KWin virtual + PipeWire virtual: VP9/Opus com áudio do sistema (440 Hz) e microfone (880 Hz, RMS/peak), MP4 H.264, GIF e gravação de região 200x120. |
| `scripts/qa/gpui_window_record_probe.sh` | Gravação de janela `weston-simple-shm` via `zkde_screencast` + PipeWire + FFmpeg: VP9/Opus 480x300 48 kHz com áudio (RMS). |
| `scripts/qa/gpui_dbus_probe.sh` | Instância única/D-Bus: `FullScreen` via D-Bus no visualizador, encaminhamento `KDBusService.CommandLine` de segunda instância salvando PNG e `OpenWithoutScreenshot`. |
| `scripts/qa/gpui_tray_probe.sh` | Bandeja StatusNotifierItem: bus, `Title`/`IconName` e `Activate` → `OpenDialog`. |
| `scripts/release/appimage_gpui_probe.sh` | Build/validação do AppImage Rust puro + GPUI. |

Workflows: `.github/workflows/ci.yml` (fmt/clippy/test workspace + smoke em
Ubuntu) e `.github/workflows/release.yml` (AppImage + SBOM CycloneDX +
checksums em tags `v*`; tags com `-alpha`/`-rc` saem como pré-release).

**QA em desktop físico** (multi-monitor real, DPR fracionário de painel e
áudio real) segue bloqueado neste ambiente (sem `/dev/dri`, display ou placa de
áudio); evidência em `fixtures/qa/f9-hardware-blocked.log`. O ambiente virtual
cobre KWin 6.8.80 com ScreenShot3 real (2 saídas/DPR 1.5), X11 com 2 monitores
e PipeWire com áudio virtual.

## Estrutura

| Caminho | Conteúdo |
|---|---|
| `crates/specrust-gpui` | App Rust puro + GPUI: CLI, UI, captura, exportação, OCR, editor, gravação, tray, D-Bus, config/i18n. |
| `crates/specrust-cli` | Parser da CLI, ajuda/versão e resolução de ativação (`ActivationPlan`). |
| `crates/specrust-config` | Leitura/escrita do `specrustrc` e migrações KConfig. |
| `crates/specrust-domain` | Tipos de domínio, geometria, seleção e nomes de arquivo. |
| `crates/specrust-capture`, `-kwin`, `-xcb` | Contratos de captura, backend ScreenShot3/2 e XCB. |
| `crates/specrust-export`, `-annotation`, `-ocr` | Exportação atômica/nomes, anotação e OCR puro. |
| `crates/specrust-ipc`, `-app` | D-Bus/instância única/atalhos/bandeja e `AppActor` de comandos. |
| `crates/specrust-record`, `-kwin` | Formatos/estado de gravação e cliente `zkde_screencast`. |
| `assets/` | Logo do projeto (`logo.png`). |
| `packaging/` | AppImage GPUI (`build_appimage_gpui.sh`), desktop, ícones, locales, dados DBus/notificação. |
| `scripts/` | `test_all.sh`, helpers, `qa/` (probes E2E) e `release/` (AppImage). |
| `fixtures/` | Dados de referência e logs de QA. |
| `docs/adr/` | Decisões de arquitetura ainda aplicáveis (KWin ScreenShot3, XCB, PipeWire, config, i18n, D-Bus). |

## Limitações

- Gravação de **janela** requer KWin/Wayland com `zkde_screencast` e PipeWire;
  gravação de tela/região funciona também em XCB. Gravação via
  `--background --record` não é suportada (use a janela/CLI `--record`).
- `ScreenShot3` requer KWin 6.8.80+; versões anteriores usam fallback
  `ScreenShot2`.
- No Wayland, o overlay de região usa `wlr-layer-shell` uma janela por saída
  (não é possível arrastar um único retângulo atravessando monitores);
  compositores sem esse protocolo caem para o recorte no visualizador.
- Texto em anotações usa fontes do sistema e entrada por `kdialog`/`zenity`
  (ou `SPECRUST_ANNOTATION_TEXT`).
- O QA em hardware físico (multi-monitor/DPR/áudio reais) precisa ser repetido
  em máquina com GPU/áudio reais; o bloqueio atual está documentado em
  `fixtures/qa/f9-hardware-blocked.log`.

## Créditos e licença

Baseado no KDE Spectacle 6.8.80 e nos autores originais do projeto. Código sob
**GPL-2.0-or-later**; textos de licenças de terceiros em `LICENSES/` e no SBOM
de cada release.
