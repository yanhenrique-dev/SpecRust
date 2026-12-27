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
    dbus dbus-broker fontconfig ttf-dejavu gnu-free-fonts glibc-locales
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
# Locale pt_BR.UTF-8 para os probes de i18n (KI18n/QLocale) em containers limpos.
# Em Arch o pacote glibc-locales já traz os locales pré-gerados; quando só há
# fontes em /usr/share/i18n/locales, gera via locale-gen.
if ! locale -a 2>/dev/null | grep -qi '^pt_BR'; then
    if [ -f /usr/share/i18n/locales/pt_BR ] && [ -f /etc/locale.gen ]; then
        grep -q '^pt_BR.UTF-8 UTF-8' /etc/locale.gen || echo 'pt_BR.UTF-8 UTF-8' >> /etc/locale.gen
        command -v locale-gen >/dev/null 2>&1 && locale-gen >/dev/null 2>&1 || true
    fi
fi
export PATH="/root/.cargo/bin:$PATH"
rustup toolchain install 1.100.0 --profile minimal --component rustfmt,clippy
rustup default 1.100.0
echo "arch_deps=ok rustc=$(rustc --version) cargo=$(cargo --version) qt=$(qmake6 -query QT_VERSION)"
