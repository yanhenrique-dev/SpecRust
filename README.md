# SpecRust

Captura e gravação de tela para KDE Plasma (Wayland) e X11, escrita em Rust puro com GPUI — sem Qt, C++ ou CMake.

[![CI](https://github.com/yanhenrique-dev/SpecRust/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/yanhenrique-dev/SpecRust/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yanhenrique-dev/SpecRust)](https://github.com/yanhenrique-dev/SpecRust/releases/latest)
[![Licença: GPL-2.0-or-later](https://img.shields.io/badge/licen%C3%A7a-GPL%2D%2D2.0%2D%2Dor%2D%2Dlater-blue.svg)](LICENSES/GPL-2.0-or-later.txt)

**Release estável mais recente: [v3.2.0](https://github.com/yanhenrique-dev/SpecRust/releases/tag/v3.2.0)** — AppImage x86_64, checksums SHA-256 e SBOM CycloneDX.

<p align="center">
  <img src="assets/logo.png" width="140" alt="Logo do SpecRust">
</p>

## Sobre

O SpecRust deriva do [KDE Spectacle](https://apps.kde.org/spectacle/) 6.8.80 e mantém a compatibilidade com as opções da CLI e o fluxo de captura do original. Tem identidade própria: app ID e D-Bus `org.specrust.SpecRust`, binário `specrust`, arquivo de configuração `specrustrc` e variáveis `SPECRUST_*`. Por isso convive com o pacote C++ `spectacle` no mesmo sistema.

A aplicação é 100% em Rust (`crates/specrust-gpui`) com interface GPUI 0.3 (`wgpu`/Vulkan). Não há Qt, KF6, QML, Kirigami, CXX-Qt, C++ nem CMake no projeto: integrações do sistema entram por crates Rust (PipeWire, arboard, ksni, zbus, ashpd) ou subprocessos (FFmpeg, Tesseract, `pactl`, `xdg-open`).

## Download e instalação

Baixe a release atual em [Releases](https://github.com/yanhenrique-dev/SpecRust/releases/latest). A v3.2.0 publica quatro arquivos:

- `specrust-3.2.0-x86_64.AppImage`
- `specrust-3.2.0-x86_64.AppImage.sha256`
- `SHA256SUMS`
- `specrust-3.2.0-sbom.cdx.json` (SBOM CycloneDX)

Baixe o AppImage junto de `SHA256SUMS` e confira o hash antes de executar:

```bash
sha256sum -c SHA256SUMS
chmod +x specrust-3.2.0-x86_64.AppImage
./specrust-3.2.0-x86_64.AppImage
```

Se preferir conferir apenas o AppImage, baixe `specrust-3.2.0-x86_64.AppImage.sha256` e rode `sha256sum -c specrust-3.2.0-x86_64.AppImage.sha256`. Os dois arquivos usam o formato padrão do `sha256sum` (hash, dois espaços e nome do arquivo), por exemplo:

```text
bd443e8f2fba2f160e028fafc1d6af4b4e29ae1959aec2d12f7d2cca59a48eb9  specrust-3.2.0-x86_64.AppImage
```

Em sistemas sem FUSE 2, execute com `APPIMAGE_EXTRACT_AND_RUN=1 ./specrust-3.2.0-x86_64.AppImage`.

Requisitos de runtime: desktop Linux com Vulkan/EGL, Wayland ou X11, fontconfig e fontes do sistema. Para gravar vídeo com áudio, mantenha PipeWire/PulseAudio em execução; o OCR usa Tesseract do sistema ou os dados `eng`/`por` embutidos no AppImage.

### Gerar o AppImage localmente

```bash
cargo build --release -p specrust-gpui --bin specrust-gpui
SPECRUST_APPIMAGE_VERSION=3.2.0 \
  scripts/release/appimage_gpui_probe.sh target/dist target/release/specrust-gpui
```

O projeto também mantém `packaging/build_appimage_gpui.sh` para montar o AppDir. O probe de release gera `target/dist/specrust-<versão>-x86_64.AppImage` e `.sha256`, valida o conteúdo (desktop GPUI, ícone, locales, tessdata, AppRun, `libpipewire-0.3`, `libxkbcommon`), testa `--version`/`--help`, captura fake em `--background` e abre o visualizador GPUI headless.

## Recursos

### Captura, overlay e editor

- Captura via KWin ScreenShot3 (com fallback ScreenShot2) e XCB: tela inteira/workspace, tela atual, janela ativa, janela sob o cursor e região retangular, com atraso, ponteiro, decorações e sombra configuráveis. No Wayland, saídas são enumeradas por `wl_output`/`xdg-output` com DPR fracionário.
- Overlay de região com a imagem congelada, máscara, borda e alças no estilo Breeze: arrastar para criar, mover e redimensionar, setas para ajuste fino, Enter/duplo clique para capturar, Esc/botão direito para cancelar e aceitação ao soltar o clique (`-k/--release-capture`). As barras flutuantes trazem anotação, opções de traço/cor e finalização (Capturar, Cancelar, Salvar, Copiar); em telas pequenas viram um painel compacto. No X11 cobre o workspace inteiro; no Wayland usa `wlr-layer-shell` por saída e recorre ao recorte no visualizador se o compositor não suportar o overlay.
- Ferramentas de anotação: selecionar região, mão livre, marca-texto, linha, seta, retângulo, elipse, pixelado, desfoque, texto e número; desfazer/refazer (20 níveis), recorte interativo e marcadores numerados. O texto usa fontes do sistema via cosmic-text.
- Tela inicial com cartões para capturar (região, tela inteira, tela atual) ou gravar (tela, região, janela).

### OCR

- Reconhecimento com Tesseract (`specrust-ocr`): detecta `tessdata`/idiomas, aplica fallback e limita a 4 idiomas, copia o texto, notifica e oferece abertura em editor.

### Salvar e copiar

- **Salvar** sobrescreve atomicamente o arquivo atual quando suportado, sem criar um novo autosave timestampado.
- **Salvar como…** usa o portal `org.freedesktop.portal.FileChooser` (`ashpd`) fora da thread da UI, com a janela principal como pai, pasta lembrada (`lastImageSaveAsLocation`/`lastImageSaveLocation`/`imageSaveLocation`), filtros para PNG, JPEG, WebP, GIF, BMP, TIFF e ICO, e extensão garantida.
- Copiar imagem (`-c/--copy-image`), copiar caminho (`-C/--copy-path`) e supressão de notificação (`-n/--nonotify`) são propagados pela segunda instância via D-Bus. O `ClipboardOwner` permanece vivo no app e um helper destacado assume a seleção quando o processo principal é curto, com payload em diretório `0700` e arquivo `0600`.

### Gravação

- FFmpeg nos formatos WebM VP9/Opus, MP4 H.264/AAC, GIF e WebP animado, para tela/workspace (ScreenShot3/XCB em ciclo), região (seleção no overlay) e janela (`queryWindowInfo` + `zkde_screencast` + PipeWire), com áudio do sistema (`<sink>.monitor`) e microfone via PulseAudio/PipeWire.
- A janela do app fica oculta durante a gravação. Para encerrar, use o atalho global, a bandeja, o botão ao reabrir a janela ou uma segunda instância; fechar o app finaliza o arquivo antes de sair. O estado de gravação só é confirmado após o início bem-sucedido, com rollback em falhas.

### Desktop, setup e atalhos

- Setup compacto no primeiro uso, sem forçar quem já tem `specrustrc`; capturas e edições explícitas são preservadas e retomadas depois do setup.
- Instalação user-local sem root de `.desktop`, ícone, serviço D-Bus e autostart `--dbus`, com escrita atômica, backup e rollback. O daemon em segundo plano sobrevive ao fechamento da janela.
- Bandeja `StatusNotifierItem` (`ksni`), atalhos globais via `KGlobalAccel` registrados sem sobrescrever customizações do usuário, notificações `notify-rust` com `Hint::DesktopEntry` e ícone absoluto gravado com segurança, e janela principal identificada como `org.specrust.SpecRust` com título `SpecRust`, ícone e barra nativa Breeze server-side (`StartupWMClass` alinhado ao `.desktop`).
- Configurações persistentes em `specrustrc` (modos, formatos, atraso, locais/templates, qualidade, áudio, OCR e editor de atalhos globais).

### Segurança e i18n

- Arquivos temporários de OCR (PNG e texto) gravados em diretório privado `0700` com `0600` e `create_new`, com limpeza e reaper; leitura de `specrustrc` ilegível não sobrescreve o arquivo; `atomic_write` usa nome único com `O_EXCL`/`0600`, `sync_all` e `rename`.
- Catálogos gettext `.mo` em Rust puro, com traduções em `packaging/locales/`.

## Uso

Sem argumentos, `specrust` abre a janela principal com a tela inicial. Sem `-b/--background`, os modos de captura abrem a interface; `-i/--new-instance` ignora a instância única/D-Bus.

| Ação | Comando |
|---|---|
| Abrir a interface | `specrust` ou `specrust -l` (`--launchonly`) |
| Capturar tela inteira em segundo plano | `specrust --background -f -o captura.png` |
| Capturar todas as telas escaladas | `specrust --background -f --scaled -o captura.png` |
| Capturar tela atual (autosave) | `specrust --background -m` |
| Capturar janela ativa / sob o cursor | `specrust --background -a` / `specrust --background -u` |
| Selecionar região na tela | `specrust -r` |
| Aceitar região ao soltar o clique | `specrust -r -k` |
| Gravar tela / região / janela | `specrust -R screen` / `specrust -R region` / `specrust -R window` (também `s`, `r`, `w`) |
| Abrir imagem existente no editor | `specrust -E imagem.png` |
| Copiar imagem ou caminho da captura | `specrust --background -c` / `specrust --background -C` |
| Sem notificação, com atraso ou esperando clique | `-n`, `-d 2000` (ms) ou `-w` |
| Incluir ponteiro; excluir decorações ou sombra | `-p`, `-e`, `-S` |
| Serviço D-Bus em segundo plano | `specrust --dbus` |
| Informações da aplicação | `--help`, `--version`, `--author`, `--license`, `--desktopfile <arquivo>` |

A lista completa das opções está em `specrust --help` (inclui `-g/--gui`, `--help-all` e `-v/--version`).

### Atalhos padrão

Definidos em `packaging/desktop/org.specrust.SpecRust.gpui.desktop` e registrados de forma não destrutiva via `KGlobalAccel` (`register_missing_defaults`): atalhos já customizados pelo usuário não são sobrescritos.

| Ação | Atalho |
|---|---|
| Abrir o SpecRust | `Print`, `Meta+Shift+S` |
| Capturar tela inteira | `Shift+Print` |
| Capturar janela ativa | `Meta+Print` |
| Capturar região | `Meta+Shift+Print` |
| Capturar janela sob o cursor | `Meta+Ctrl+Print` |
| Gravar tela | `Meta+Alt+R` |
| Gravar região | `Meta+Shift+R`, `Meta+R` |
| Gravar janela | `Meta+Ctrl+R` |

### D-Bus / IPC

O serviço roda sob o nome `org.specrust.SpecRust` com a interface `org.specrust.SpecRust` em `/` (`specrust --dbus` inicia o serviço/autostart em segundo plano):

- **Métodos:** `FullScreen`, `CurrentScreen`, `ActiveWindow`, `WindowUnderCursor`, `RectangularRegion`, `RecordRegion`, `RecordScreen`, `RecordWindow`, `OpenWithoutScreenshot`, `StartAgent`.
- **Sinais:** `ScreenshotTaken`, `ScreenshotFailed`, `RecordingTaken`, `RecordingFailed`.

Também são servidas `org.kde.KDBusService.CommandLine` (encaminhamento de uma segunda instância sem matar a primária) e `org.freedesktop.Application`.

## Compilação

Requer o Rust nightly fixado em `rust-toolchain.toml` (`nightly-2026-12-16`, componentes `rustfmt` e `clippy`). Em Arch Linux, `scripts/arch_deps.sh` instala as dependências de build e QA. Em Ubuntu, instale também `pkg-config libpipewire-0.3-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev clang libclang-dev` (`pipewire-sys` usa bindgen).

```bash
cargo build -p specrust-gpui --bin specrust-gpui
cargo test --workspace --all-targets
```

Para QA e gravação com áudio: `ffmpeg`, `ffprobe`, `pactl`, `pipewire`, `pipewire-pulse`, `wireplumber`, `tesseract`, `kdialog`/`zenity`, `xdg-desktop-portal(-kde)`, `weston-simple-shm`, `xdotool`, `wayland-scanner` e `gcc`.

## QA e testes

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
scripts/test_all.sh              # grupos padrão: unit,gpui
scripts/test_all.sh --groups gpui
scripts/test_all.sh --list
```

O runner `scripts/test_all.sh` imprime `PASS/FAIL/SKIP` e grava logs em `fixtures/qa/test-all/`; `test_all=ok` exige zero falhas. O grupo `unit` roda fmt, clippy e testes do workspace; o grupo `gpui` roda os probes abaixo.

| Script | O que valida |
|---|---|
| `scripts/qa/gpui_smoke.sh` | CLI/versão/ajuda, captura fake em `--background`, janela GPUI headless. |
| `scripts/qa/gpui_kwin_probe.sh` | KWin 6.8.80 virtual com ScreenShot3 real, 2 saídas e DPR 1.5: workspace, tela atual, `--scaled` e visualizador. |
| `scripts/qa/gpui_region_probe.sh` | Overlay de região em KWin virtual: arraste/Enter/Esc via `org_kde_kwin_fake_input`, crop conferido pixel a pixel, edição inline e botões da barra. |
| `scripts/qa/gpui_region_record_probe.sh` | Gravação de região pelo overlay: janela oculta durante a captura, WebM VP9 válido, finalização por segunda instância/D-Bus. |
| `scripts/qa/gpui_x11_probe.sh` | Xorg dummy com 2 monitores RandR e DPR 1.5: captura XCB, visualizador e overlay com arraste real via `xdotool`. |
| `scripts/qa/gpui_record_probe.sh` | Gravação em KWin virtual + PipeWire virtual: VP9/Opus com áudio do sistema e microfone, MP4 H.264, GIF e região. |
| `scripts/qa/gpui_window_record_probe.sh` | Gravação de janela `weston-simple-shm` via `zkde_screencast` + PipeWire + FFmpeg com áudio. |
| `scripts/qa/gpui_dbus_probe.sh` | Instância única/D-Bus: `FullScreen`, encaminhamento `KDBusService.CommandLine` e `OpenWithoutScreenshot`. |
| `scripts/qa/gpui_tray_probe.sh` | Bandeja StatusNotifierItem: bus, `Title`/`IconName` e `Activate` → `OpenDialog`. |
| `scripts/release/appimage_gpui_probe.sh` | Build e validação do AppImage Rust puro + GPUI. |

Workflows: `.github/workflows/ci.yml` (fmt/clippy/test do workspace + smoke em Ubuntu) e `.github/workflows/release.yml` (AppImage + SBOM CycloneDX + checksums em tags `v*`; tags `-alpha`/`-rc` saem como pré-release).

O QA em desktop físico (multi-monitor real, DPR fracionário de painel e áudio real) segue bloqueado na VPS, sem `/dev/dri`, display ou placa de áudio; o registro está em `fixtures/qa/f9-hardware-blocked.log`. O ambiente virtual cobre KWin 6.8.80 com ScreenShot3 real (2 saídas/DPR 1.5), X11 com 2 monitores e PipeWire com áudio virtual.

## Estrutura

| Caminho | Conteúdo |
|---|---|
| `crates/specrust-gpui` | App Rust puro + GPUI: CLI, UI, captura, exportação, OCR, editor, gravação, bandeja, D-Bus, config/i18n. |
| `crates/specrust-cli` | Parser da CLI, ajuda/versão e resolução de ativação (`ActivationPlan`). |
| `crates/specrust-config` | Leitura/escrita do `specrustrc` e migrações KConfig. |
| `crates/specrust-domain` | Tipos de domínio, geometria, seleção e nomes de arquivo. |
| `crates/specrust-capture`, `-kwin`, `-xcb` | Contratos de captura, backend ScreenShot3/2 e XCB. |
| `crates/specrust-export`, `-annotation`, `-ocr` | Exportação atômica, anotação e OCR. |
| `crates/specrust-ipc`, `-app` | D-Bus, instância única, atalhos, bandeja e `AppActor` de comandos. |
| `crates/specrust-record`, `-kwin` | Formatos/estado de gravação e cliente `zkde_screencast`. |
| `assets/` | Logo do projeto (`logo.png`). |
| `packaging/` | AppImage GPUI (`build_appimage_gpui.sh`), desktop, ícones, locales e dados D-Bus/notificação. |
| `scripts/` | `test_all.sh`, `arch_deps.sh`, `qa/` (probes E2E) e `release/` (AppImage). |
| `fixtures/` | Dados de referência e logs de QA. |
| `docs/adr/` | Decisões de arquitetura vigentes. |
| `LICENSES/` | Texto da GPL-2.0-or-later e licenças de terceiros. |

## Limitações

- O smoke visual em KDE físico/Wayland real (clipboard com Klipper, portal Salvar como, logo e barra da janela, setup, atalhos e daemon) ainda não foi executado na VPS; ver `fixtures/qa/f9-hardware-blocked.log`.
- Gravação de **janela** requer KWin/Wayland com `zkde_screencast` e PipeWire; gravação de tela/região também funciona em XCB. `--background --record` não é suportado.
- `ScreenShot3` requer KWin 6.8.80+; versões anteriores usam o fallback `ScreenShot2`.
- No Wayland, o overlay de região usa `wlr-layer-shell` com uma janela por saída: não é possível arrastar um único retângulo atravessando monitores. Compositores sem esse protocolo caem para o recorte no visualizador.
- Há backlog de gravação e CLI para múltiplos monitores.
- Texto em anotações usa `kdialog`/`zenity` ou a variável `SPECRUST_ANNOTATION_TEXT`.

## Créditos e licença

Derivado do KDE Spectacle 6.8.80 e dos autores originais listados em `specrust --author`. Código sob **GPL-2.0-or-later** (`LICENSES/GPL-2.0-or-later.txt`); licenças de terceiros em `LICENSES/THIRD-PARTY.md` e `LICENSES/RUST-CRATES.md`, além do SBOM CycloneDX (`specrust-3.2.0-sbom.cdx.json`) em cada release.
