# Cutover e rollback — Spectacle C++ → spectacle-rs

- **Pacote separado:** durante alpha/beta instale `spectacle-rs` (prefixo próprio ou
  `--prefix ~/.local`), sem sobrescrever `/usr/bin/spectacle` do pacote C++.
- **Dual-run:** `spectacle` (C++ 6.8.x) e `spectacle-rs`/binário Rust coexistem;
  compare `--help` (oráculo em `fixtures/help/spectacle-installed-*-en.txt`),
  `--version` (`spectacle 2.0.0 (base Spectacle 6.8.80)`) e o `spectaclerc`
  compartilhado (`SPECTACLE_CONFIG` para isolar testes). O Rust lê/grava o mesmo
  formato KConfig, preservando `[Annotations]`, `[ViewerWindow]` e chaves
  desconhecidas, e aplica as 5 migrações `kconf_update` de forma idempotente.
- **Empacotamento:** `packaging/install.sh --prefix /usr --destdir D --binary ...`
  instala binário, `.desktop` (9 ações), `spectacle.notifyrc`, AppStream, service
  D-Bus/systemd, 58 locales `.mo`, docs, 10 arquivos de licenças (`LICENSES/*`) e
  `install-manifest.txt` (SHA-256). `packaging/uninstall.sh --prefix /usr --destdir D`
  remove só os arquivos do manifesto (0 restantes).
  - **Tarball:** `packaging/build_tarball.sh` gera
    `spectacle-rs-2.0.0-<arch>.tar.gz` + `.sha256` (determinístico, PKG-01).
  - **Arch/CachyOS:** `packaging/arch/PKGBUILD` (`makepkg -f --nodeps --skipchecksums`
    validado como usuário não-root; gera `spectacle-rs-2.0.0-1-x86_64.pkg.tar.zst`
    com 225 entradas, binário, 58 locales, service e licenças).
  - **Debian/Ubuntu:** `packaging/build_deb.sh` gera `spectacle-rs_2.0.0_amd64.deb`
    (`ar`: `debian-binary`, `control.tar.gz`, `data.tar.gz`; `control` com
    `Package: spectacle-rs`, `Version: 1:2.0.0-1`, `Architecture: amd64`;
    83 arquivos, 58 locales, 10 licenças, binário executa `--version`).
  - **Flatpak:** `packaging/flatpak/org.kde.spectacle.rust.yml` + `cargo-sources.json`
    (runtime `org.kde.Platform/Sdk//6.12` + `rust-stable//26.08`; módulos reais
    `kColorPicker`, `KPipeWire`, `layer-shell-qt`, `kquickimageeditor`, `leptonica`
    e `tesseract`; build offline de crates). `scripts/flatpak_probe.sh` executa
    `flatpak-builder`, instala o repositório local e valida `--version`, viewer
    offscreen com captura fake, imports QML (`org.kde.kquickimageeditor`) e OCR
    (`active=["eng"]`) + bundle `.flatpak`; log `fixtures/spikes/f9-flatpak-probe.log`
    (`flatpak_probe=ok`, bundle 97.891.648 bytes, SHA-256 `8723d9a1…`).
- **Release (PKG-10):** `.github/workflows/release.yml` roda fmt/clippy/test,
  `scripts/reproducible_build.sh`, gera tarball + `.deb` + SBOM CycloneDX 1.4
  (164 componentes) + `SHA256SUMS`, executa `scripts/release_probe.sh`
  (destroot limpo, smoke `--version`/`--help`, QML offscreen e X11/Xvfb) e
  `scripts/package_probe.sh` (install/uninstall, tarball, `.deb`, Arch se
  disponível). Em host com KWin, `scripts/kwin_live_probe.sh` valida captura
  KWin real, overlay de região e gravação KWin→PipeWire.
- **Cutover final (F9.7):** `packaging/arch/PKGBUILD` declara
  `provides=('spectacle') conflicts=('spectacle') replaces=('spectacle')` e
  `epoch=2` (o C++ é `1:6.8.4-1`; o pacote Rust é `2:2.0.0-1`, upgrade válido
  para `pacman -Su`). O binário continua instalado em `/usr/bin/spectacle`; em
  transação interativa `pacman -U` pergunta “Remove spectacle? [y/N]” (aceite
  `y`); em automação o probe remove o C++ com `pacman -R spectacle` e instala
  `pacman -U spectacle-rs-2:2.0.0-1-x86_64.pkg.tar.zst`.
  Evidência real em container Arch (`fixtures/spikes/f9-cutover-probe.log`,
  `scripts/cutover_probe.sh`): C++ `1:6.8.4-1` (SHA-256 `44384a3e…`) →
  `spectacle-rs 2:2.0.0-1` com `/usr/bin/spectacle` pertencendo a
  `spectacle-rs`, `pacman -Q spectacle` resolvendo `spectacle-rs`, versão
  `spectacle 2.0.0 (base Spectacle 6.8.80)` e `spectaclerc` preservado →
  rollback `pacman -R spectacle-rs && pacman -S spectacle` restaurando o C++
  `6.8.4` com o mesmo SHA-256 e o `spectaclerc` intacto (`cutover_probe=ok`).
- **Rollback:** desinstale `spectacle-rs` (ou restaure o pacote C++
  `spectacle` 6.8.x do gerenciador da distro), mantenha o `spectaclerc` intacto
  — o C++ 6.8.x lê o mesmo arquivo, já que o Rust preserva grupos/chaves
  desconhecidos e formatação compatível.

## Evidências F8.6 (testado)

- `fixtures/spikes/f84-rollback-probe.log` (`scripts/rollback_probe.sh`):
  - C++ instalado: `spectacle 1:6.8.4-1`, `/usr/bin/spectacle` pertence ao
    pacote `spectacle`, `--version` = `spectacle 6.8.4`, SHA-256
    `44384a3e…6ad49a9`;
  - Rust grava `spectaclerc` via `SettingsStore`
    (`captureDelay=1.5`, `captureMode=ActiveWindow`, `autoSaveImage=true`,
    `imageFilenameTemplate=Rollback_<yyyy><MM><dd>`) e `kreadconfig6` lê todos
    os valores de volta;
  - `packaging/install.sh` em destdir isolado: `spectacle 2.0.0 (base Spectacle
    6.8.80)`, 83 arquivos;
  - rollback: `uninstall.sh` remove tudo (`rust_uninstalled_remaining=0`), o
    binário C++ continua com o mesmo SHA-256 (`cpp_binary_unchanged=1`) e
    `spectacle 6.8.4`, pacote `spectacle 1:6.8.4-1` intacto;
  - `spectaclerc` preservado (1126 bytes) e relido pelo mesmo `kreadconfig6`
    após o rollback (`captureDelay=1.5`).
- `fixtures/spikes/f84-package-probe.log`: instalador com **83 arquivos**
  (58 locales, 4 ícones, 10 licenças), uninstall → `remaining_files=0`, smoke
  QML offscreen do binário instalado (`installed_qml_smoke=ok`), tarball
  reprodutível, `.deb` (`deb_files=83`, `deb_locales=58`, `deb_licenses=10`) e
  `makepkg` real (`makepkg_exit=0`, `arch_members=225`, `arch_bin=1`,
  `arch_locales=58`).
- `fixtures/spikes/f84-release-probe.log`: SBOM CycloneDX 1.4 com 164
  componentes, `SHA256SUMS` verificado (`tar.gz`, `.deb`, SBOM), smoke
  offscreen e X11/Xvfb verdes, uninstall 0 arquivos.
- `fixtures/spikes/f84-kwin-live-probe.log`: KWin 6.8.4 virtual headless —
  captura real `backend=kwin` PNG 320×200, overlay de região recortando para
  120×80 e gravação real `zkde_screencast_unstable_v1` + KPipeWireRecord
  (WebM VP9 320×200, `RECORDING_EVENT saved+exported`).
- `fixtures/spikes/f84-reproducible-build.log`: binário e tarball
  reproduzíveis (`reproducible_result binary=1 tarball=1`).

## Evidências F9.7 (QA/cutover)

- **CI GitHub Actions (real):** `.github/workflows/ci.yml` passou a rodar
  fmt/clippy/test (`--all-targets`) em container Arch Linux (Qt 6.12/KF6 6.33,
  `scripts/arch_deps.sh`, `lld` para link cxx-qt) porque Ubuntu 24.04 não tem
  KF6/Qt>=6.5. Runs verdes: `52053792457` (commit `0092045`), `52058251515`
  (commit `a2eb872`) e `52061301742` (commit `f6bfbfa`); log `fixtures/spikes/f9-ci-github.log`.
- **Release workflow (real dispatch):** `.github/workflows/release.yml` executa
  no container Arch: fmt/clippy/test, `reproducible_build.sh`, tarball + `.deb`
  + SBOM e `SHA256SUMS`, `release_probe.sh`, `package_probe.sh`,
  `kwin_live_probe.sh`, `kwin_multioutput_probe.sh` e `cap_probe.sh`, com
  upload de artefato. Run `52061310559` em `rewrite/rust`/`main` (commit `f6bfbfa`)
  concluído com sucesso; artefato `spectacle-rs-2.0.0` baixado e verificado
  localmente (`SHA256SUMS` OK para tarball, `.deb` e SBOM de 164 componentes;
  log `fixtures/spikes/f9-release-github.log`).
- **Publicação oficial `v2.0.0` (GitHub Release):** tag anotada `v2.0.0`
  (commit `c2fbd48`) publicada em `main`; o release workflow rodou em
  `52068283609` (`push` de tag, `conclusion=success`) e criou o GitHub Release
  `https://github.com/yanhenrique-dev/spectacle-rust/releases/tag/v2.0.0`
  (`draft=false`, `prerelease=false`) com 9 assets: tarball, `.deb`, SBOM,
  pacote Arch `spectacle-rs-2_2.0.0-1-x86_64.pkg.tar.zst` (o `:` do epoch é
  renomeado para `_` porque GitHub rejeita `:` em asset; o `.PKGINFO` mantém
  `pkgver = 2:2.0.0-1`), `SHA256SUMS`, bundle Flatpak e checksums. Todos os
  assets foram baixados com `gh release download` e passaram em `sha256sum -c`
  (`fixtures/spikes/f9-release-published.log`, `release_assets_verified=ok`).
  O workflow agora cria GitHub Release automaticamente em push de tags `v*`
  (`gh release create`); CI do commit `c2fbd48` verde no run `52068280737`.
- **Flatpak real:** `fixtures/spikes/f9-flatpak-probe.log` —
  `flatpak_stubs_present=0`, `flatpak_qml_imports=ok`, `OCR_EVENT init
  success=true available=["ara","chi_sim","deu","eng","fra","jpn","nld","rus","spa","tur"]
  active=["eng"]`, viewer fake `backend=fake width=320 height=200 viewer=true
  windows=1`, bundle `org.kde.spectacle.rust.flatpak` 97.891.648 bytes
  SHA-256 `8723d9a1e4289c0b54aaec316d2ac21773f0fe28f112dd1c7c0e0bdc96c617d9`.
- **KWin multi-output:** `fixtures/spikes/f9-kwin-multioutput.log` —
  `screens=2 screen_names=Virtual-0,Virtual-1 grab_bits=111 shutter_bits=1`;
  `AllScreens` 640×200 com `sub_geometries=0,0,320,200,1;320,0,320,200,1`;
  `AllScreensScaled` 640×200; overlay de região em 2 telas (`overlays=2
  screens=2 image_rect=QRectF(0,0 640x200)`), crop 120×80, exit 0
  (`kwin_multioutput_probe=ok`, após `spectacle_qt_main_shutdown` fechar as
  CaptureWindows antes do retorno do main).
- **Cutover/rollback Arch real:** `fixtures/spikes/f9-cutover-probe.log` —
  `cutover_probe=ok` (detalhes na seção Cutover final acima).
- **Regressões de empacotamento:** `fixtures/spikes/f84-package-probe.log`
  (83 arquivos, 58 locales, 10 licenças, smoke QML ok, tarball reprodutível,
  `.deb`, `makepkg_exit=0` com `spectacle-rs-2:2.0.0-1-x86_64.pkg.tar.zst`
  225 entradas), `fixtures/spikes/f84-release-probe.log` (SBOM CycloneDX 1.4
  164 componentes, SHA-256 ok, offscreen/X11 smoke ok, 0 arquivos restantes),
  `fixtures/spikes/f84-rollback-probe.log` (rollback C++ 6.8.4 + config).
- **Limitação de hardware:** este ambiente não tem desktop físico/GPU/áudio
  (`/dev/dri` ausente, sem sessão Wayland/X11 física); QA em desktop Wayland/X11
  físico multi-monitor/DPR fracionário/áudio real e KWin ScreenShot3 E2E
  continuam como validação manual/hardware fora da matriz; checagem de ambiente
  em `fixtures/spikes/f9-hardware-blocked.log` (`dri=absent`, sem DISPLAY/WAYLAND_DISPLAY,
  `snd` somente sequencer/timer, KWin 6.8.4 só ScreenShot2).
