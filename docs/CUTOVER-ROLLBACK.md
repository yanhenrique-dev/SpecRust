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
  D-Bus/systemd, 58 locales `.mo`, docs e `install-manifest.txt` (SHA-256).
  `packaging/uninstall.sh --prefix /usr --destdir D` remove pelo manifesto.
  `packaging/build_tarball.sh` gera `spectacle-rs-2.0.0-<arch>.tar.gz` + `.sha256`.
- **Cutover final (F9/release):** só no release final trocar o pacote `spectacle`
  ou usar `replaces/conflicts` no gerenciador; antes disso manter `spectacle-rs`
  separado.
- **Rollback:** desinstale `spectacle-rs` (ou restaure o pacote C++
  `spectacle` 6.8.x do gerenciador da distro), mantenha o `spectaclerc` intacto
  — o C++ 6.8.x lê o mesmo arquivo, já que o Rust preserva grupos/chaves
  desconhecidos e formatação compatível. Para QA: rode o binário C++ instalado
  (`spectacle --version`) e depois reinstale `spectacle-rs` em prefixo separado.
