# Licenças de terceiros — specrust

O binário `specrust` é distribuído sob **GPL-2.0-or-later**
(`GPL-2.0-or-later.txt`). Ele usa/liga em tempo de build ou runtime os
componentes abaixo; os textos completos das licenças aplicáveis ficam em
`share/licenses/specrust/` (e em `/usr/share/licenses/` nos pacotes da
distro):

| Componente | Versão de referência | Licença | Texto incluído |
|---|---|---|---|
| PipeWire (`libpipewire-0.3` / `libspa-0.2`) | 1.x | MIT | `MIT.txt` |
| Tesseract OCR + dados de idioma | 5.x / `tessdata_fast` | Apache-2.0 | `Apache-2.0.txt` |
| FFmpeg (subprocesso em runtime) | 7+/8+ | LGPL/GPL conforme build do sistema | não embutido |
| Rust crates (`Cargo.lock`) | ver `RUST-CRATES.md` / SBOM | MIT / Apache-2.0 / BSD / MPL-2.0 / etc. | `MIT.txt`, `Apache-2.0.txt`, `BSD-2-Clause.txt` + SBOM |

O QQML/C++/Qt/KF6/KQuickImageEditor/KPipeWire/Prison/Purpose não fazem mais
parte do projeto. Os avisos de copyright e SPDX dos arquivos originais
migrados do KDE Spectacle 6.8.80 foram preservados nos fontes
(`SPDX-FileCopyrightText` / `SPDX-License-Identifier`). Os textos integrais de
licenças de crates específicas estão em `LICENSES/RUST-CRATES.md` (gerado por
`scripts/generate_licenses.py`) e no SBOM CycloneDX
(`scripts/generate_sbom.py`).
