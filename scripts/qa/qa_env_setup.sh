#!/usr/bin/env bash
# Prepara o ambiente de QA virtual em Arch Linux:
#  - dependências de build/execução (Qt6/KF6, PipeWire, Xorg dummy, Wayland...);
#  - KDecoration3, PlasmaWaylandProtocols e KWin master (6.8.80+) com
#    org.kde.KWin.ScreenShot3 instalados em /opt/kwin-master, sem tocar no
#    KWin do sistema (6.8.4, que só expõe ScreenShot2).
# Uso (root): scripts/qa/qa_env_setup.sh
# Depois:     scripts/qa/qa_env_probe.sh > fixtures/qa/qa-env-probe.log
set -euo pipefail
if ! command -v pacman >/dev/null 2>&1; then
    echo "qa_env_setup: requer Arch Linux (pacman)" >&2
    exit 1
fi
[ "$(id -u)" -eq 0 ] || { echo "qa_env_setup: rode como root" >&2; exit 1; }
prefix="${KWIN_MASTER_PREFIX:-/opt/kwin-master}"
jobs="${QA_JOBS:-$(nproc 2>/dev/null || echo 4)}"

packages=(
    base-devel git cmake ninja extra-cmake-modules pkgconf
    qt6-base qt6-declarative qt6-svg qt6-wayland vulkan-headers
    wayland wayland-protocols wayland-utils
    libdrm libinput libepoxy libcanberra libxcvt lcms2
    kwayland kglobalacceld knighttime kdecoration kscreenlocker
    pipewire pipewire-pulse wireplumber libpulse
    ffmpeg tesseract tesseract-data-eng
    xorg-server xf86-video-dummy xorg-xrandr xorg-xrdb xorg-xwd xorg-xdpyinfo xdotool
    xorg-server-xvfb weston
)
pacman -S --noconfirm --needed "${packages[@]}"
if ! pkg-config --exists libdisplay-info 2>/dev/null; then
    pacman -S --noconfirm --needed libdisplay-info
fi
export PATH="/root/.cargo/bin:$PATH"

if [ -x "$prefix/bin/kwin_wayland" ] && [ "${FORCE_KWIN_REBUILD:-0}" != "1" ]; then
    echo "kwin_master_ready=1 prefix=$prefix version=$("$prefix/bin/kwin_wayland" --version 2>/dev/null | head -1)"
    exit 0
fi

src_root="${KWIN_MASTER_SRC:-/opt}"
build_root="${KWIN_MASTER_BUILD:-/opt}"
mkdir -p "$prefix"

build_install() {
    local name="$1" repo="$2"
    shift 2
    local src="$src_root/$name-src" build="$build_root/$name-build"
    if [ ! -d "$src/.git" ]; then
        git clone --depth 1 "$repo" "$src"
    fi
    rm -rf "$build"
    cmake -S "$src" -B "$build" -G Ninja \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$prefix" \
        -DCMAKE_PREFIX_PATH="$prefix" \
        -DBUILD_TESTING=OFF "$@"
    ninja -C "$build" -j"$jobs"
    ninja -C "$build" install
}

# Ordem: KDecoration3 -> PlasmaWaylandProtocols -> KWin (todas do master,
# compatíveis entre si; o KWin 6.8.80 usa APIs novas de KDecoration3).
build_install kdecoration https://invent.kde.org/plasma/kdecoration.git
build_install pwp https://invent.kde.org/libraries/plasma-wayland-protocols.git
build_install kwin https://invent.kde.org/plasma/kwin.git \
    -DKWIN_BUILD_KCMS=OFF -DKWIN_BUILD_DECORATIONS=OFF -DKWIN_BUILD_OVERVIEW=OFF \
    -DKWIN_BUILD_RUNNERS=OFF -DKWIN_BUILD_NOTIFICATIONS=OFF -DKWIN_BUILD_SCREENLOCKER=OFF \
    -DKWIN_BUILD_X11=OFF -DKWIN_BUILD_TABBOX=OFF -DKWIN_BUILD_GLOBALSHORTCUTS=OFF \
    -DKWIN_BUILD_SET_CAP_SYS_NICE=OFF

echo "kwin_master_ready=1 prefix=$prefix version=$("$prefix/bin/kwin_wayland" --version 2>/dev/null | head -1)"
echo "qa_env_setup=ok"
