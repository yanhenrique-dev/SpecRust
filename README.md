<p align="center">
  <img src="assets/logo.png" width="160" alt="Logo do SpecRust">
</p>

<h1 align="center">SpecRust</h1>

<p align="center">
  Captura de tela e gravação de tela para KDE Plasma (Wayland) e X11,<br>
  em Rust; interface em migração de QML/Kirigami (CXX-Qt) para Rust puro + GPUI.
</p>

<p align="center">
  <a href="https://github.com/yanhenrique-dev/SpecRust/actions/workflows/ci.yml"><img src="https://github.com/yanhenrique-dev/SpecRust/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/yanhenrique-dev/SpecRust/releases/latest"><img src="https://img.shields.io/github/v/release/yanhenrique-dev/SpecRust" alt="Última release"></a>
  <img src="https://img.shields.io/badge/licen%C3%A7a-GPL--2.0--or--later-blue.svg" alt="GPL-2.0-or-later">
</p>

## Sobre

**SpecRust** é um utilitário de captura e gravação de tela para KDE Plasma e
X11, derivado do [KDE Spectacle](https://apps.kde.org/spectacle/) (base 6.8.80).
Mantém as opções da CLI e o fluxo de captura/gravação do Spectacle, com
identidade própria: app ID e D-Bus `org.specrust.SpecRust`, binário `specrust`,
arquivo de configuração `specrustrc` e variáveis de ambiente `SPECRUST_*`.
Por ser um rebrand completo, pode conviver com o pacote C++ `spectacle`.

O núcleo é escrito em Rust. O crate `crates/specrust-gpui` é o app principal
(Rust puro + GPUI, sem Qt/C++/CMake): CLI, config `specrustrc`, i18n gettext
`.mo`, captura KWin/XCB/Wayland (ScreenShot3 real), atraso configurável,
exportação local (incluindo Salvar como via xdg-desktop-portal e copiar
caminho),
visualizador com anotações (retângulo, elipse, linha, seta, marca-texto, mão
livre, desfoque, pixelado, texto e número), recorte e desfazer, seleção de
região, OCR via
Tesseract CLI (cópia automática para a área de transferência, notificação e
abertura em editor), cópia de imagem, configurações editáveis, notificações
desktop, D-Bus/instância única (`org.specrust.SpecRust`, `KDBusService` e
atalhos `KGlobalAccel`), bandeja StatusNotifierItem (`ksni`) e gravação de
tela/workspace/região/janela com FFmpeg (WebM VP9/Opus, MP4 H264/AAC, GIF,
WebP) e áudio do sistema/microfone via PipeWire/PulseAudio — tela/região por
ScreenShot3/XCB e janela por `zkde_screencast` + PipeWire. O crate
`crates/specrust-qt` (QML/Kirigami via CXX-Qt) permanece no repositório como
app legado de referência até a paridade final dos fluxos ainda não portados
(texto/número nas anotações, editor de atalhos e alguns campos de
preferências — já cobertos na branch de migração, restando a remoção final do
app legado).

A captura usa `org.kde.KWin.ScreenShot3` com fallback para `ScreenShot2` no
Plasma/KWin e o backend XCB em sessões X11. O app GPUI grava em ciclos de
captura ScreenShot3/XCB alimentando o FFmpeg e, para janelas, captura pelo
PipeWire via `zkde_screencast` (sem KPipeWire C++). Probes do app GPUI:
`scripts/qa/gpui_smoke.sh`, `gpui_kwin_probe.sh`, `gpui_x11_probe.sh`,
`gpui_record_probe.sh`, `gpui_window_record_probe.sh`, `gpui_dbus_probe.sh`,
`gpui_tray_probe.sh` e `scripts/release/appimage_gpui_probe.sh`.

## Recursos

- Captura de tela inteira, tela atual, janela ativa, janela sob o cursor,
  região retangular, com atraso, ponteiro, decoração e sombra configuráveis.
- Editor de anotações integrado (KQuickImageEditor): lápis, linhas, setas,
  retângulos, elipses, texto, marcador, pixelado, blur, número, recorte.
- Extração de texto por OCR com Tesseract, múltiplos idiomas e cópia para a área
  de transferência.
- Exportação local, cópia de imagem/caminho, arrastar e soltar, compartilhamento
  (Purpose), impressão, QR code e abertura em aplicativos externos.
- Gravação de tela/janela/região em vídeo com áudio do sistema e microfone.
- Visualizador interno, bandeja do sistema, notificações e diálogo de
  preferências completo.
- Interface traduzida para 58 idiomas e integração com o tema claro/escuro do KDE.

## Instalação

A release pública atual é a **v3.0.0-alpha.2** (pré-release): o AppImage do
app **Rust puro + GPUI**, sem Qt/C++/CMake, com dados OCR `eng`/`por`, desktop
próprio e `libpipewire-0.3` embutida para gravação de janela via PipeWire. A release anterior **v2.1.0** (`spectacle-rs`) e a série 3.0.0 com
interface Qt/QML legada seguem disponíveis no histórico; o Flatpak não é
distribuído por enquanto.

### AppImage Rust puro + GPUI (v3.0.0-alpha.2)

Baixe `specrust-3.0.0-alpha.2-x86_64.AppImage` em
[Releases](https://github.com/yanhenrique-dev/SpecRust/releases/latest):

```bash
chmod +x specrust-3.0.0-alpha.2-x86_64.AppImage
./specrust-3.0.0-alpha.2-x86_64.AppImage
```

Em sistemas sem FUSE 2 use
`APPIMAGE_EXTRACT_AND_RUN=1 ./specrust-3.0.0-alpha.2-x86_64.AppImage`.
O AppImage depende do stack gráfico do host (Vulkan/EGL, Wayland/X11,
fontconfig) e usa Tesseract do sistema ou os dados embutidos `eng`/`por`; a
biblioteca `libpipewire-0.3` vai embutida. Para gravar vídeo com áudio é
necessário PipeWire/PulseAudio em execução. Limitações desta alpha:
texto/número nas anotações, editor de atalhos e alguns campos de preferências
ainda não foram portados; o app Qt/QML legado permanece no repositório até a
remoção final do C++/CMake.

Para gerar e validar o AppImage localmente (inclusive com sufixo de versão):

```bash
cargo build --release -p specrust-gpui --bin specrust-gpui
SPECRUST_APPIMAGE_VERSION=3.0.0-alpha.2 \
  scripts/release/appimage_gpui_probe.sh target/dist target/release/specrust-gpui
```

O pacote sai em `target/dist/specrust-<versão>-x86_64.AppImage` com `.sha256`;
o probe confere versão, conteúdo extraído, captura fake `--background` e
visualizador headless.

### AppImage Qt/QML (legado, em preparação)

O AppImage do app Qt/QML legado é autocontido (Qt 6, KF6, QML, KPipeWire,
KQuickImageEditor, Tesseract e dados de OCR `eng`/`por`):

```bash
chmod +x specrust-3.0.0-x86_64.AppImage
./specrust-3.0.0-x86_64.AppImage
```

Em sistemas sem FUSE 2 use `APPIMAGE_EXTRACT_AND_RUN=1 ./specrust-3.0.0-x86_64.AppImage`.

### Arch Linux / CachyOS

O pacote `specrust-3.0.0-1-x86_64.pkg.tar.zst` instala o binário `specrust`,
o desktop `org.specrust.SpecRust.desktop` e os serviços D-Bus/systemd próprios.
Ele não declara conflito com o pacote C++ `spectacle` e pode coexistir com ele:

```bash
sudo pacman -U specrust-3.0.0-1-x86_64.pkg.tar.zst
```

Para remover o SpecRust (o `spectacle` C++, se instalado, e o arquivo de
configuração `~/.config/specrustrc` permanecem intactos):

```bash
sudo pacman -R specrust
```

### Debian/Ubuntu

O pacote `specrust_3.0.0_amd64.deb` contém o binário e os recursos, mas usa
a stack Qt 6/KF6 instalada no sistema:

```bash
sudo apt install ./specrust_3.0.0_amd64.deb
```

### Tarball genérico

```bash
sudo tar -xzf specrust-3.0.0-x86_64.tar.gz -C /
```

### Checksums e SBOM

Cada release publica `SHA256SUMS`, arquivos `.sha256` e o SBOM CycloneDX
`specrust-3.0.0-sbom.cdx.json`. Para conferir:

```bash
sha256sum -c SHA256SUMS
```

## Uso

```bash
specrust                 # abre a interface gráfica
specrust -b -f -o a.png  # captura a tela inteira em segundo plano e salva
specrust -r              # captura uma região interativa
specrust -m              # captura a tela atual
specrust -a              # captura a janela ativa
specrust -u              # captura a janela sob o cursor
specrust -R s            # grava a tela (-R r região, -R w janela)
specrust -E image.png    # edita uma imagem existente
specrust --help
```

As opções, atalhos e comportamento seguem a base KDE Spectacle 6.8.80; o
arquivo de configuração fica em `~/.config/specrustrc`.

## Compilação

Requisitos: Linux com Qt 6.11+ e KDE Frameworks 6.30+ (testado com Qt 6.12.1 e
KF6 6.33), Rust 1.100 (fixado em `rust-toolchain.toml`), CMake/Ninja, KPipeWire,
KQuickImageEditor, LayerShellQt, Tesseract, PipeWire e Weston/KWin para os
testes. Em Arch Linux, `scripts/arch_deps.sh` instala as dependências.

```bash
cargo build --release --locked -p specrust-qt --bin specrust
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

O binário fica em `target/release/specrust`. Para instalar em um diretório
temporário (destroot) ou gerar pacotes:

```bash
packaging/install.sh --prefix /usr --destdir /tmp/root --binary target/release/specrust
packaging/build_tarball.sh target/dist target/release/specrust
packaging/build_deb.sh target/dist target/release/specrust
packaging/build_appimage.sh target/dist target/release/specrust
```

## QA e empacotamento

A suíte completa roda com um comando:

```bash
scripts/test_all.sh                 # unit, qt, cli, scripts, kwin, packaging, repro, appimage
scripts/test_all.sh --groups qt,kwin
scripts/test_all.sh --groups gpui    # fmt/clippy/test GPUI + smoke + KWin/X11 + AppImage GPUI
scripts/test_all.sh --list
```

O runner executa cada caso com timeout, grava o log em `fixtures/qa/test-all/`
e imprime um resumo `PASS/FAIL/SKIP`; `test_all=ok` exige zero falhas.
Casos que dependem de ferramentas ausentes (KWin master, Docker, Flatpak) são
reportados como `SKIP`. O grupo `release` (Flatpak/Docker) é opcional:
`scripts/test_all.sh --groups release`.

Grupos:

| Grupo | O que cobre |
|---|---|
| `unit` | `cargo fmt --check`, `clippy -D warnings` e `cargo test --workspace --all-targets`. |
| `qt` | Harnesses QML e probes offscreen: Settings, Selection, Geometry, Models, diálogo de Preferências, Export, Pages, Annotation, OCR, Overlay, I18N e SYS. |
| `cli` | `cli_probe`, `ipc_probe` (D-Bus) e dual-run contra o KDE Spectacle C++ instalado. |
| `scripts` | Probes do binário/main e do backend de captura (mocks ScreenShot3/2, XCB em Xvfb, Weston). |
| `kwin` | KWin Wayland ao vivo (ScreenShot2/ScreenShot3, gravação PipeWire), multi-output e QA virtual (2 saídas, DPR 1.5, áudio real via PipeWire, X11 2 monitores). |
| `packaging` | Release probe (SBOM/checksums/smoke), destroot, tarball, `.deb`, `makepkg` Arch e rollback. |
| `repro` | Build reproduzível (binário + tarball). |
| `appimage` | Build e smoke do AppImage (offscreen, container limpo opcional). |
| `release` | Coexistência/rollback do pacote Arch via Docker e Flatpak. |

Scripts individuais:

| Script | O que valida |
|---|---|
| `scripts/qa/qa_env_setup.sh` | Prepara em Arch o KWin master (ScreenShot3), Xorg dummy, PipeWire e ferramentas de QA em `/opt/kwin-master`. |
| `scripts/qa/qa_env_probe.sh` | Wayland/KWin ScreenShot3 real com 2 saídas e DPR 1.5, overlay multi-tela, gravação VP9+Opus com áudio do sistema e microfone em PipeWire, e X11 com 2 monitores RandR e DPR 1.5. |
| `scripts/qa/kwin_live_probe.sh` | Captura e gravação ao vivo em KWin (ScreenShot2/ScreenShot3) com PipeWire. |
| `scripts/qa/kwin_multioutput_probe.sh` | KWin virtual com 2 saídas e overlay de região multi-tela. |
| `scripts/qa/cap_probe.sh` | Seleção de backend, modos, atraso, cancelamento/erro, XCB em Xvfb e mock D-Bus ScreenShot3/ScreenShot2. |
| `scripts/qa/overlay_probe.sh`, `i18n_probe.sh`, `sys_probe.sh`, `f82_main_probe.sh`, `dual_run_probe.sh` | Probes específicos de overlay, internacionalização, sessão/log, binário principal e paridade com o C++. |
| `scripts/qa/qa_env_setup.sh` / `qa_env_probe.sh` | Ambiente virtual de QA (KWin master, Xorg dummy, PipeWire). |
| `scripts/release/appimage_probe.sh` | Build do AppImage Qt/QML, smoke offscreen, OCR embutido e (opcional) container limpo. |
| `scripts/release/appimage_gpui_probe.sh` | Build e smoke do AppImage Rust puro + GPUI: versão, conteúdo extraído (desktop/ícone/tessdata/AppRun), captura fake e visualizador headless. |
| `scripts/release/flatpak_probe.sh` | Build/instalação/execução do Flatpak e bundle `.flatpak`. |
| `scripts/release/package_probe.sh` | Destroot, tarball determinístico, `.deb`, `makepkg` Arch e manifesto. |
| `scripts/release/release_probe.sh` / `scripts/release/reproducible_build.sh` | SBOM, checksums, smoke X11/offscreen e build reproduzível. |
| `scripts/release/cutover_probe.sh` / `rollback_probe.sh` | Coexistência/rollback do pacote Arch `specrust` com pacman real. |
| `scripts/qa/gpui_smoke.sh`, `gpui_kwin_probe.sh`, `gpui_x11_probe.sh`, `gpui_record_probe.sh`, `gpui_window_record_probe.sh`, `gpui_dbus_probe.sh`, `gpui_tray_probe.sh` | Smoke do app Rust puro/GPUI, E2E KWin ScreenShot3 (2 saídas, DPR 1.5), X11 Xorg dummy (2 monitores, DPR 1.5), gravação VP9/Opus com áudio do sistema/microfone em KWin+PipeWire virtuais (tela, região e janela via zkde_screencast+PipeWire), D-Bus/instância única com encaminhamento de argumentos e bandeja StatusNotifierItem (Title/IconName/Activate); grupo `gpui` do `test_all.sh` agrega tudo com o AppImage GPUI. |

Logs das últimas execuções ficam em `fixtures/qa/`. O workflow
`.github/workflows/ci-gpui.yml` roda `fmt`, `clippy`, testes e smoke do app
Rust puro + GPUI em Ubuntu; `.github/workflows/release.yml` gera e publica o
AppImage Rust puro + GPUI, SBOM CycloneDX e checksums em tags `v*` (tags com
`-alpha`/`-rc` saem como pré-release). O workflow `.github/workflows/ci.yml`
cobre o app legado Qt/QML (`fmt`, `clippy`, testes e grupos `qt,cli,scripts` em
container Arch). A fronteira C++/Rust antiga está descrita em
`docs/CPP-GLUE.md`.

## Estrutura

| Caminho | Conteúdo |
|---|---|
| `crates/specrust-domain` | Tipos de domínio, motor de nomes de arquivo, geometria e seleção. |
| `crates/specrust-config` | Leitura/escrita do `specrustrc` e migrações KConfig. |
| `crates/specrust-cli` | Parser da CLI, ajuda/versão e resolução de modos. |
| `crates/specrust-ipc` | D-Bus `org.specrust.SpecRust`, instância única, atalhos e assets desktop. |
| `crates/specrust-capture`, `-kwin`, `-xcb` | Contratos de captura, backend KWin ScreenShot3/2 e backend XCB. |
| `crates/specrust-export`, `-annotation`, `-ocr` | Exportação, anotação e OCR. |
| `crates/specrust-record`, `-kwin` | Formatos/estado de gravação e screencast KWin/PipeWire. |
| `crates/specrust-app` | Ator de aplicação e keepalive. |
| `crates/specrust-qt` | Binário `specrust`, ponte CXX-Qt e QML/Kirigami em `src/`/`qml/`; cola C++ e harnesses em `cpp/` (ver `docs/CPP-GLUE.md`). |
| `crates/specrust-gpui` | Aplicação em migração para Rust puro + GPUI (sem Qt/C++/CMake): CLI, config, i18n `.mo`, captura KWin/XCB, exportação, OCR, clipboard/notificações, editor de anotações/recorte, região e configurações. |
| `assets/` | Logo do projeto. |
| `packaging/` | Ícones, `.desktop`, AppStream, traduções, D-Bus/systemd, Flatpak, PKGBUILD e scripts de pacote. |
| `scripts/` | Runner `test_all.sh`, helpers de build e de geração de SBOM/licenças; `qa/` (probes de comportamento) e `release/` (empacotamento, reproducibilidade, Flatpak/AppImage/cutover). |
| `fixtures/` | Dados de referência dos testes e logs de QA. |
| `docs/` | Build reproduzível, fronteira C++/Rust (`CPP-GLUE.md`) e decisões de arquitetura (`docs/adr/`). |

## Limitações

- A gravação de tela depende de Wayland com KWin e PipeWire; em X11 a captura de
  imagem funciona, mas a gravação não é suportada.
- `ScreenShot3` requer KWin 6.8.80+ (Plasma em desenvolvimento/testes); KWin
  6.8.x usa automaticamente o fallback `ScreenShot2`.
- O `.deb` não embute Qt/KF6; para sistemas sem essas bibliotecas prefira o
  AppImage.
- A release `v3.0.0-alpha.2` publica o app GPUI com captura/edição/OCR,
  gravação de tela/região/janela com áudio, D-Bus/instância única, atalhos
  globais e bandeja StatusNotifierItem. Ainda não portados nesta branch:
  texto/número nas anotações, editor de atalhos e alguns campos de
  preferências; o app Qt/QML legado permanece até esses fluxos e a remoção
  final de C++/CMake.
- O QA em hardware físico (multi-monitor real, DPR fracionário de painel e placa
  de áudio física) deve ser repetido em uma máquina com GPU/áudio reais; o
  ambiente virtual cobre Wayland com 2 saídas, X11 com 2 monitores e áudio via
  PipeWire. O bloqueio atual está em `fixtures/qa/f9-hardware-blocked.log`.

## Créditos e licença

Baseado no KDE Spectacle 6.8.80 e nos autores originais do projeto. O código é
distribuído sob **GPL-2.0-or-later**; os textos de licenças de terceiros estão
em `LICENSES/` e no SBOM de cada release.
