# Licenças de terceiros — spectacle-rs

O binário `spectacle` é distribuído sob **GPL-2.0-or-later**
(`GPL-2.0-or-later.txt`). Ele usa/liga em tempo de build ou runtime os
componentes abaixo; os textos completos das licenças aplicáveis ficam em
`share/licenses/spectacle-rs/` (e em `/usr/share/licenses/` nos pacotes da
distro):

| Componente | Versão de referência | Licença | Texto incluído |
|---|---|---|---|
| Qt 6 (Core/Gui/Quick/QuickControls2/Widgets/DBus/Test/PrintSupport) | 6.11+ (testado 6.12.1) | LGPL-3.0-only / GPL-3.0-only (ou comercial) | `LGPL-3.0-only.txt`, `GPL-3.0-only.txt` |
| KDE Frameworks 6 (KConfig, KI18n, KIO, KNotifications, KStatusNotifierItem, KGlobalAccel, KWindowSystem, KCoreAddons, KConfigWidgets, KXmlGui, KGuiAddons) | 6.30+ (testado 6.33.0) | LGPL-2.0-or-later / LGPL-2.1-or-later / GPL-2.0-or-later | `LGPL-2.1-or-later.txt`, `GPL-2.0-or-later.txt` |
| KQuickImageEditor | 0.7.0.1 | BSD-2-Clause | `BSD-2-Clause.txt` |
| KPipeWire / PipeWire | 6.8.4 / 1.x | LGPL-2.1-or-later / MIT | `LGPL-2.1-or-later.txt`, `MIT.txt` |
| Tesseract OCR + dados de idioma | 5.5.5 / 4.1.0 | Apache-2.0 | `Apache-2.0.txt` |
| GStreamer (libs base/bad) | 1.28.x | LGPL-2.1-or-later | `LGPL-2.1-or-later.txt` |
| Prison / Purpose | 6.33.0 | LGPL-2.0-or-later | `LGPL-2.1-or-later.txt` |
| Rust crates (`Cargo.lock`) | ver `RUST-CRATES.md` / SBOM | MIT / Apache-2.0 / BSD / MPL-2.0 / etc. | `MIT.txt`, `Apache-2.0.txt`, `BSD-2-Clause.txt` + SBOM |
| `qt-build-utils` (vendorizado em `vendor/qt-build-utils`) | 0.10.0 (patches PKG-01) | MIT OR Apache-2.0 | `MIT.txt`, `Apache-2.0.txt` (ver `vendor/README.md`) |

Os avisos de copyright e SPDX dos arquivos originais migrados do Spectacle
6.8.80 foram preservados nos fontes (`SPDX-FileCopyrightText` /
`SPDX-License-Identifier`). Os textos integrais de licenças de crates
específicas estão listados em `LICENSES/RUST-CRATES.md` (gerado por
`scripts/generate_licenses.py`) e no SBOM CycloneDX (`scripts/generate_sbom.py`).

A crate `qt-build-utils` 0.10.0 é mantida em `vendor/qt-build-utils` com dois
patches de reprodutibilidade documentados em `vendor/README.md`; o restante do
código é idêntico ao upstream KDAB/cxx-qt.
