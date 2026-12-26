# Licenças de terceiros — spectacle-rs

O binário `spectacle` usa em tempo de build/runtime bibliotecas do sistema,
mantidas em seus próprios pacotes (os textos completos ficam em
`/usr/share/licenses` ou nos pacotes de cada distro):

- **Qt 6** (QtCore/QtGui/QtQuick/QtQuickControls2/QtWidgets/QtDBus/QtTest/QtPrintSupport): LGPL-3.0/GPL-3.0 (Qt Company).
- **KDE Frameworks 6** (KConfig, KI18n, KIO, KNotifications, KStatusNotifierItem, KGlobalAccel, KQuickImageEditor, Prison/Purpose, KPipeWire): LGPL-2.0-or-later/GPL-2.0-or-later, conforme cada framework.
- **KQuickImageEditor**: BSD-2-Clause.
- **Tesseract OCR**: Apache-2.0; dados de idioma (`*.traineddata`) Apache-2.0.
- **PipeWire / GStreamer** (quando usados pela gravação): MIT / LGPL-2.1-or-later.
- **Rust crates** (Cargo.lock): listadas no SBOM (`scripts/generate_sbom.py`).

O código deste repositório é distribuído sob **GPL-2.0-or-later**
(`LICENSES/GPL-2.0-or-later.txt`), preservando os avisos de copyright dos
arquivos originais migrados.
