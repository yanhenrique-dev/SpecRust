#!/usr/bin/env bash
# Constrói e valida o AppImage do spectacle-rs:
#  - build via packaging/build_appimage.sh (linuxdeploy + plugin-qt);
#  - --version, SHA-256, smoke offscreen com viewer + OCR (eng/por embutidos);
#  - opcional (APPIMAGE_DOCKER_CLEAN=1): smoke em container Arch sem Qt/PipeWire.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/release/spectacle}"
mkdir -p "$out_dir"
out_dir="$(cd "$out_dir" && pwd)"
out_dir_parent="$(dirname "$out_dir")"
mkdir -p "$out_dir_parent/tmp"
work="$(mktemp -d "$out_dir_parent/tmp/appimage-probe.XXXXXX")"
trap 'rm -rf "$work"' EXIT
export TMPDIR="$out_dir_parent/tmp"

echo "AppImage probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$binary" | awk '{print $1}')"
packaging/build_appimage.sh "$out_dir" "$binary" > "$work/build.log" 2>&1 || {
    echo "appimage_probe=failed(build_appimage)"; tail -60 "$work/build.log"; exit 1; }
appimage="$out_dir/spectacle-rs-2.1.0-x86_64.AppImage"
[ -x "$appimage" ] || { echo "appimage_probe=failed(sem AppImage)"; exit 1; }
size="$(stat -c %s "$appimage")"
sha="$(sha256sum "$appimage" | awk '{print $1}')"
echo "appimage=$appimage bytes=$size sha256=$sha"
[ "$size" -gt 50000000 ] || { echo "appimage_probe=failed(tamanho $size)"; exit 1; }
( cd "$out_dir" && sha256sum -c "$(basename "$appimage").sha256" )

version="$(APPIMAGE_EXTRACT_AND_RUN=1 "$appimage" --version)"
echo "appimage_version=$version"
echo "$version" | grep -q "spectacle 2.1.0 (base Spectacle 6.8.80)"

mkdir -p "$work/home" "$work/share/knotifications6"
cp packaging/desktop/spectacle.notifyrc "$work/share/knotifications6/"
: > "$work/empty.rc"
HOME="$work/home" XDG_DATA_DIRS="$work/share:${XDG_DATA_DIRS:-/usr/share}" \
    LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
    SPECTACLE_CONFIG="$work/empty.rc" SPECTACLE_MAIN_NO_KGLOBALACCEL=1 \
    SPECTACLE_CAPTURE_FAKE=1 SPECTACLE_MAIN_PROBE_TIMEOUT_MS=1200 \
    APPIMAGE_EXTRACT_AND_RUN=1 timeout 35 "$appimage" --new-instance -f \
    > "$work/viewer.log" 2>&1 || { echo "appimage_probe=failed(viewer)"; tail -30 "$work/viewer.log"; exit 1; }
grep -E "SPECTACLE_MAIN_PLATFORM|SPECTACLE_MAIN_CAPTURE_RESULT|OCR_EVENT|SPECTACLE_MAIN_PROBE|Could not|not found|Error" "$work/viewer.log" | head -15 || true
grep -q "SPECTACLE_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 .*viewer=true" "$work/viewer.log"
grep -q 'OCR_EVENT init success=true available=\["eng", "por"\]' "$work/viewer.log"
grep -q "SPECTACLE_MAIN_PROBE result=timeout" "$work/viewer.log"
if grep -qE "Could not find the Qt platform plugin|module .* is not installed|QML .* error" "$work/viewer.log"; then
    echo "appimage_probe=failed(erro de runtime/QML)"; exit 1
fi
echo "appimage_offscreen_viewer=ok ocr_languages=eng,por"

if [ "${APPIMAGE_DOCKER_CLEAN:-0}" = "1" ] && command -v docker >/dev/null 2>&1; then
    docker run --rm -v "$out_dir":/dist:ro archlinux:latest bash -c '
        set -euo pipefail
        pacman -Sy --noconfirm --needed libx11 libegl fontconfig freetype2 harfbuzz fribidi libxcb >/dev/null 2>&1
        qt_libs="$(find /usr/lib -maxdepth 1 -name 'libQt6*' | wc -l)"
        pw_libs="$(find /usr/lib -maxdepth 1 -name 'libpipewire*' | wc -l)"
        echo "container_qt_libs=$qt_libs container_pipewire_libs=$pw_libs"
        if [ "$qt_libs" != "0" ] || [ "$pw_libs" != "0" ]; then
            echo "container nao esta limpo (Qt/PipeWire do sistema presentes)"; exit 1
        fi
        mkdir -p /work/home /work/share/knotifications6
        cp /dist/spectacle-rs-2.1.0-x86_64.AppImage /work/app.AppImage
        chmod +x /work/app.AppImage
        cd /work
        APPIMAGE_EXTRACT_AND_RUN=1 ./app.AppImage --version | grep -q "spectacle 2.1.0 (base Spectacle 6.8.80)"
        : > /work/empty.rc
        HOME=/work/home LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
            SPECTACLE_CONFIG=/work/empty.rc SPECTACLE_MAIN_NO_KGLOBALACCEL=1 \
            SPECTACLE_CAPTURE_FAKE=1 SPECTACLE_MAIN_PROBE_TIMEOUT_MS=1200 \
            APPIMAGE_EXTRACT_AND_RUN=1 timeout 30 ./app.AppImage --new-instance -f \
            > /work/viewer.log 2>&1
        grep -E "SPECTACLE_MAIN_CAPTURE_RESULT|OCR_EVENT|SPECTACLE_MAIN_PROBE" /work/viewer.log
        grep -q "SPECTACLE_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 .*viewer=true" /work/viewer.log
        grep -q "OCR_EVENT init success=true available=\[\"eng\", \"por\"\]" /work/viewer.log
        echo "container_clean_smoke=ok"
    ' | tee "$work/docker.log"
    grep -q "container_clean_smoke=ok" "$work/docker.log"
    echo "appimage_container_clean=ok"
fi

echo "appimage_probe=ok"
