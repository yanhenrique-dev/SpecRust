#!/usr/bin/env bash
# Dependências de build/QA em Arch Linux para o app Rust puro + GPUI
# (sem Qt/KF6/CMake). Uso (dentro de Arch, como root): scripts/arch_deps.sh
set -euo pipefail
if ! command -v pacman >/dev/null 2>&1; then
    echo "arch_deps.sh: requer Arch Linux (pacman)" >&2
    exit 1
fi
packages=(
    base-devel git curl lld rustup pkgconf file gettext desktop-file-utils
    dbus dbus-broker fontconfig ttf-dejavu gnu-free-fonts glibc-locales
    pipewire pipewire-pulse wireplumber wireplumber pulseaudio-utils ffmpeg
    wayland wayland-protocols wayland-utils
    tesseract tesseract-data-eng tesseract-data-afr
    clang
    xorg-server xorg-server-xvfb xorg-xrandr xorg-xprop xorg-xwd xorg-xdpyinfo xdotool
    weston xdg-desktop-portal xdg-desktop-portal-kde
)
pacman -Syu --noconfirm --needed "${packages[@]}"
if ! locale -a 2>/dev/null | grep -qi '^pt_BR'; then
    if [ -f /usr/share/i18n/locales/pt_BR ] && [ -f /etc/locale.gen ]; then
        grep -q '^pt_BR.UTF-8 UTF-8' /etc/locale.gen || echo 'pt_BR.UTF-8 UTF-8' >> /etc/locale.gen
        command -v locale-gen >/dev/null 2>&1 && locale-gen >/dev/null 2>&1 || true
    fi
fi
export PATH="/root/.cargo/bin:$PATH"
rustup toolchain install nightly-2026-12-16 --profile minimal --component rustfmt,clippy
rustup default nightly-2026-12-16
echo "arch_deps=ok rustc=$(rustc --version) cargo=$(cargo --version)"
