# Changelog — spectacle-rs

## [2.0.0] — base Spectacle 6.8.80 (migração Rust/Trilha A)

- **F0–F2:** workspace Rust, ADRs 0001–0013, domínio/geometria/filename, config KConfig + 5 migrações, captura KWin ScreenShot2/3 e XCB.
- **F3–F6:** casca QML/Kirigami via CXX-Qt, exportação/KIO/clipboard/impressão/QR/Purpose/DnD, gravação KPipeWire, OCR Tesseract e anotação KQuickImageEditor.
- **F7:** CLI compatível (`spectacle-cli`), D-Bus `org.kde.Spectacle`/instância única/desktop actions (`spectacle-ipc`), `KGlobalAccel`, SettingsDialog completo (General/Image/Video/Shortcuts), notificações/notifyrc, Unity Launcher, locales (58 `.po`), AppStream e auditoria de configuração.
- **F8:** `AppActor` puro, binário/main `spectacle`, captura KWin/fake→viewer/export, gravação, instalador/tarball/cutover-rollback, PKG assets e workflows de CI/release.
