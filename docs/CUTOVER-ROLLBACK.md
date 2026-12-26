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
  - **Flatpak:** `packaging/flatpak/org.kde.spectacle.rust.yml` (manifesto
    YAML validado; build real do Flatpak fica para QA com `flatpak-builder`).
- **Release (PKG-10):** `.github/workflows/release.yml` roda fmt/clippy/test,
  `scripts/reproducible_build.sh`, gera tarball + `.deb` + SBOM CycloneDX 1.4
  (164 componentes) + `SHA256SUMS`, executa `scripts/release_probe.sh`
  (destroot limpo, smoke `--version`/`--help`, QML offscreen e X11/Xvfb) e
  `scripts/package_probe.sh` (install/uninstall, tarball, `.deb`, Arch se
  disponível). Em host com KWin, `scripts/kwin_live_probe.sh` valida captura
  KWin real, overlay de região e gravação KWin→PipeWire.
- **Cutover final (F9/release):** só no release final trocar o pacote `spectacle`
  ou usar `replaces/conflicts` no gerenciador; antes disso manter `spectacle-rs`
  separado. O `PKGBUILD` já traz o comentário para o release final.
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
