# Build reproduzível — PKG-01

O binário `spectacle` e o tarball `spectacle-rs-2.0.0-<arch>.tar.gz` podem ser
reconstruídos de forma bit-a-bit idêntica com a toolchain fixa do repositório.

## O que é fixado

- **Toolchain Rust:** `rust-toolchain.toml` fixa `channel = "1.100.0"`; os
  workflows (`ci.yml`, `release.yml`) instalam explicitamente `1.100.0`.
- **Dependências:** `Cargo.lock` é versionado (`--locked` em todos os builds),
  com `vendor/qt-build-utils` aplicado via `[patch.crates-io]` (ver
  `vendor/README.md`).
- **Data/hora:** `SOURCE_DATE_EPOCH=1767225600` (2026-01-01T00:00:00Z) em
  `scripts/reproducible_build.sh` e no workflow de release.
- **Caminhos:** `RUSTFLAGS="--remap-path-prefix=$repo=/build/spectacle-rs"`,
  `CARGO_INCREMENTAL=0`, `CARGO_TARGET_DIR=target/repro`.
- **Recursos Qt:** o patch em `vendor/qt-build-utils/src/tool/rcc.rs` repassa
  `SOURCE_DATE_EPOCH` e `QT_RCC_SOURCE_DATE_OVERRIDE=1` ao `rcc` (o upstream
  limpava o ambiente com `env_clear()`), removendo o timestamp variável do
  `qt_resource_struct` dos `.qrc` gerados pelo `cxx-qt-build`.
- **Ordem de link:** o patch em `QtBuild::new` ordena/deduplica os módulos Qt
  coletados pelo `cxx-qt-build` em `HashSet`; sem isso `DT_NEEDED`,
  `.gnu.version_r`, `.dynstr` e `.dynamic` variavam entre builds.
- **Tarball:** `packaging/build_tarball.sh` usa `tar --sort=name
  --mtime=@$SOURCE_DATE_EPOCH --owner=0 --group=0 --numeric-owner` e `gzip -n`.

## Como reproduzir

```bash
scripts/reproducible_build.sh
```

O script reconstrói o binário do zero, força a recompilação dos crates do
workspace e compara SHA-256 dos dois binários e de dois tarballs independentes.
O workflow `.github/workflows/release.yml` executa o mesmo script antes de gerar
o `.deb`, o SBOM e os checksums.

## Evidência

`fixtures/spikes/f84-reproducible-build.log` (execução local, Arch Linux,
Qt 6.12.1, KF6 6.33.0):

- `toolchain=1.100.0`, `cargo_lock_versioned=1`
- `binary_hash_1 = binary_hash_2` → `binary_reproducible=1`
- `tarball_hash_1 = tarball_hash_2` → `tarball_reproducible=1`
- `reproducible_result binary=1 tarball=1`

Os hashes completos ficam no log da execução. O `SOURCE_DATE_EPOCH` também é
usado por `packaging/build_deb.sh` (mtime/owner/ordem fixos em
`control.tar.gz`/`data.tar.gz`) e por `packaging/build_tarball.sh`.

## Limitações conhecidas

- A reprodução bit-a-bit vale para a mesma combinação de versões do sistema
  (Qt/KF6/compilador/linker) e para o mesmo caminho remapeado; versões
  diferentes de bibliotecas do sistema produzem outro binário.
- O tarball contém o binário e os assets; o `.deb` contém os mesmos arquivos
  instalados pelo `packaging/install.sh`, também com metadata fixa.
