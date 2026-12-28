# Migração para Rust puro + GPUI

Direção aprovada: **remover C++ e CMake do projeto** (inclusive Qt/KF6/QML/cxx-qt e
todos os harnesses C++) e reescrever a camada de aplicação/UI em Rust puro. GPUI
(com `wgpu`/Vulkan) é a toolkit de UI adotada. Bibliotecas nativas do sistema podem
ser usadas por bindings Rust oficiais ou subprocessos (ex.: PipeWire via crates
Rust, Tesseract via CLI/FFI, D-Bus/portais), sem C++/CMake próprios.

A migração acontece na branch `rewrite/pure-rust-gpui`, lado a lado com o app
Qt/QML atual (`crates/specrust-qt`), que só será removido quando houver paridade
validada.

## Fases

1. **Fundação (em andamento)**
   - Novo crate `crates/specrust-gpui` com binário `specrust-gpui` (GPUI 0.3 +
     `gpui_platform`, toolchain nightly fixada).
   - CLI/help/versão/autor/licença reaproveitando `specrust-cli` puro.
   - Config `specrustrc` puro (`specrust-config`), i18n gettext `.mo` em Rust puro.
   - Captura KWin/XCB/fake em Rust puro (sem `QScreen`/Qt): detecção de plataforma,
     seleção KWin/XCB/Null, composição e fallback fake.
   - Visualizador GPUI com captura, salvar em PNG/JPEG/WebP e página de
     configurações (leitura).
   - `--background` com captura e exportação local em Rust puro.
2. **UI principal em GPUI**
   - Diálogo de lançamento, visualizador, menus/atalhos, overlay de seleção de
     região em GPUI, configurações completas (4 páginas), preferências OCR.
   - Substituir `QClipboard`/`QFileDialog`/`QPrinter` por `arboard`, portais
     (`ashpd`) e crates Rust; notificações `notify-rust`; tray `ksni`.
3. **Anotação, OCR e gravação**
   - Editor de anotações nativo em GPUI (substitui KQuickImageEditor).
   - OCR via Tesseract (subprocesso ou crate FFI) e preferências em Rust.
   - Gravação via PipeWire/FFmpeg em Rust puro (substitui KPipeWireRecord).
4. **Corte final**
   - Remover `crates/specrust-qt` (C++/QML/cxx-qt), `vendor/qt-build-utils`,
     dependências Qt/KF6, scripts/harnesses C++/QML e CMake.
   - Atualizar empacotamento (AppImage/deb/Arch/tarball) sem Qt/KF6/CMake,
     CI/testes e documentação; binário final `specrust`.

## Mapa de substituição

| Hoje (Qt/KDE/C++) | Alvo Rust puro |
|---|---|
| QML/Kirigami + cxx-qt | GPUI 0.3 (`gpui_platform_linux`, wgpu/Vulkan) |
| `QScreen`/`QGuiApplication` | env Wayland/X11, RandR (`x11rb`), wl_output |
| KQuickImageEditor (C++) | editor de anotações GPUI |
| KPipeWireRecord (C++) | crates `pipewire`/`libspa` + FFmpeg |
| Tesseract via C++ shim | Tesseract (subprocesso/FFI) |
| KNotification/KIO/Purpose/Prison | `notify-rust`, `ashpd`, `arboard`, `qrcode` |
| QSettings/KConfig | `specrust-config` (`specrustrc`) |
| KLocalizedString/QTranslator | parser `.mo` gettext em Rust puro |
