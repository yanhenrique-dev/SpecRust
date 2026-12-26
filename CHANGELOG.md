# Changelog — spectacle-rs

## [2.0.0] — base Spectacle 6.8.80 (migração Rust/Trilha A)

- **F0–F2:** workspace Rust, ADRs 0001–0013, domínio/geometria/filename, config KConfig + 5 migrações, captura KWin ScreenShot2/3 e XCB.
- **F3–F6:** casca QML/Kirigami via CXX-Qt, exportação/KIO/clipboard/impressão/QR/Purpose/DnD, gravação KPipeWire, OCR Tesseract e anotação KQuickImageEditor.
- **F7:** CLI compatível (`spectacle-cli`), D-Bus `org.kde.Spectacle`/instância única/desktop actions (`spectacle-ipc`), `KGlobalAccel`, SettingsDialog completo (General/Image/Video/Shortcuts), notificações/notifyrc, Unity Launcher, locales (58 `.po`), AppStream e auditoria de configuração.
- **F8:** `AppActor` puro, binário/main `spectacle`, captura KWin/fake→viewer/export, gravação, instalador/tarball/cutover-rollback, PKG assets e workflows de CI/release.
- **F9.2 (EXP 46/46):** defaults do primeiro uso traduzidos e persistidos uma única vez (pastas/templates de imagem e vídeo), matriz de qualidade por formato detectada nos testes, CopyPath de URL remota em imagem/vídeo e títulos do viewer `Unsaved*` → nome do arquivo salvo.
- **F9.1 (OVL 35/38):** probe do overlay ampliado para 80 checagens (máscaras, contorno/DPR, alças, lupa, labels, dicas, barras/ações, posicionamento/colisão, drag/z-order, cancelar preservando viewer, RTL) e atalhos de janela Escape/Preferences/Ctrl+N/F1 em `CaptureWindow`; `annotation_probe` cobre a dica do CropTool (72/0).
- **F8.6:** build reproduzível (toolchain 1.100.0 + `vendor/qt-build-utils`), 10 arquivos de licenças de terceiros + auditoria de 163 crates, `makepkg` real, `.deb` via `ar`, release probe com SBOM/checksums/smoke offscreen+X11, rollback testado com `kreadconfig6`, overlay de região recortando imagem real e validação ao vivo KWin→PipeWire (captura ScreenShot2 e gravação VP9 em KWin virtual headless); correção do tick de início/fim de gravação e do `ExportManager` em `--dbus`.
