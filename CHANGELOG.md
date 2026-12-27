# Changelog — spectacle-rs

## [2.1.0] — 2026-12-27 (base Spectacle 6.8.80)

### Adicionado

- **AppImage autocontido** (`spectacle-rs-2.1.0-x86_64.AppImage`) com Qt 6, KF6,
  QML/Kirigami, KPipeWire, KQuickImageEditor, Tesseract e dados de OCR `eng`/`por`;
  publicado no GitHub Release com checksum SHA-256.
- **Logo do projeto** (`assets/logo.png`) aplicado aos ícones do aplicativo
  (16–1024 px) e ao README.
- **QA virtual reproduzível** (`scripts/qa_env_setup.sh` e
  `scripts/qa_env_probe.sh`): KWin 6.8.80+ compilado com ScreenShot3 real,
  2 saídas Wayland em DPR fracionário 1.5, overlay de região multi-tela, áudio
  real via PipeWire (system audio e microfone) e X11 com 2 monitores RandR e DPR
  1.5. Log em `fixtures/qa/qa-env-probe.log`.
- **ScreenShot3 validado ao vivo**: captura e gravação E2E em KWin master
  (`backend=kwin-screenshot3 version=ScreenShot3`), com fallback ScreenShot2
  mantido para KWin 6.8.x. O log de plataforma agora informa `kwin_backend`.
- Novos scripts de QA e empacotamento: `scripts/appimage_probe.sh`,
  `scripts/qa_env_setup.sh`, `scripts/qa_env_probe.sh` e
  `packaging/build_appimage.sh`.
- CI/release passam a gerar e anexar o AppImage; `scripts/package_probe.sh`
  exporta o pacote Arch para o artefato.

### Corrigido e melhorado

- Encerramento limpo das janelas de captura no teardown QML/QSG (corrige crash
  intermitente com múltiplos overlays).
- Build portável para Flatpak (`/app`) e detecção de headers/bibliotecas Qt/KF6;
  `lld` no container Arch para link dos initializers CXX-Qt.
- Pacote Arch com epoch `2`, `provides/conflicts/replaces` de `spectacle` e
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
