#!/usr/bin/env bash
# Dependências de build/QA em Arch Linux (Qt 6.12 + KF6 + KQuickImageEditor +
# KPipeWire + LayerShellQt + Tesseract + KWin/PipeWire/Weston/Xvfb) usadas no
# CI/release em container Arch e reproduzíveis no host Arch.
# Uso (dentro de Arch, como root):
#   scripts/arch_deps.sh
# O chamador deve exportar PATH="/root/.cargo/bin:$PATH" depois (rustup).
set -euo pipefail
if ! command -v pacman >/dev/null 2>&1; then
    echo "arch_deps.sh: requer Arch Linux (pacman)" >&2
    exit 1
fi
packages=(
    base-devel git curl lld rustup pkgconf cmake ninja file gettext glib2 desktop-file-utils
    dbus dbus-broker fontconfig ttf-dejavu
    xorg-server-xvfb xorg-xprop xdotool weston kwin
    pipewire pipewire-pulse wireplumber ffmpeg wayland wayland-protocols
    qt6-base qt6-declarative qt6-tools qt6-multimedia qt6-svg qt6-5compat qt6-imageformats
    tesseract tesseract-data-eng tesseract-data-afr
    kconfig ki18n kio knotifications kstatusnotifieritem kglobalaccel kwindowsystem
    kconfigwidgets kxmlgui kguiaddons kcoreaddons kcrash kdbusaddons kauth kcodecs
    kcolorscheme kcompletion kiconthemes kitemviews kjobwidgets knewstuff kpackage
    kservice solid sonnet karchive kfilemetadata prison purpose
    kquickimageeditor kpipewire layer-shell-qt
)
pacman -Syu --noconfirm --needed "${packages[@]}"
export PATH="/root/.cargo/bin:$PATH"
rustup toolchain install 1.100.0 --profile minimal --component rustfmt,clippy
rustup default 1.100.0
echo "arch_deps=ok rustc=$(rustc --version) cargo=$(cargo --version) qt=$(qmake6 -query QT_VERSION)"
