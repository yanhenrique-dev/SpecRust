#!/usr/bin/env bash
# Constrói e valida o AppImage do app Rust puro + GPUI (sem Qt/C++/CMake):
#  - build via packaging/build_appimage_gpui.sh;
#  - --version/--help, conteúdo extraído (desktop/ícone/tessdata/AppRun);
#  - captura fake --background gerando PNG 320x200 e visualizador headless.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/release/specrust-gpui}"
mkdir -p "$out_dir"
out_dir="$(cd "$out_dir" && pwd)"
out_dir_parent="$(dirname "$out_dir")"
mkdir -p "$out_dir_parent/tmp"
work="$(mktemp -d "$out_dir_parent/tmp/appimage-gpui-probe.XXXXXX")"
trap 'rm -rf "$work"' EXIT
export TMPDIR="$out_dir_parent/tmp"

version="${SPECRUST_APPIMAGE_VERSION:-3.2.0}"
echo "GPUI AppImage probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary_sha256=$(sha256sum "$binary" | awk '{print $1}')"
packaging/build_appimage_gpui.sh "$out_dir" "$binary" > "$work/build.log" 2>&1 || {
    echo "appimage_gpui_probe=failed(build_appimage_gpui)"; tail -60 "$work/build.log"; exit 1; }
appimage="$out_dir/specrust-${version}-x86_64.AppImage"
[ -x "$appimage" ] || { echo "appimage_gpui_probe=failed(sem AppImage)"; exit 1; }
size="$(stat -c %s "$appimage")"
sha="$(sha256sum "$appimage" | awk '{print $1}')"
echo "appimage=$appimage bytes=$size sha256=$sha"
[ "$size" -gt 1000000 ] || { echo "appimage_gpui_probe=failed(tamanho $size)"; exit 1; }
( cd "$out_dir" && sha256sum -c "$(basename "$appimage").sha256" )

version="$(APPIMAGE_EXTRACT_AND_RUN=1 "$appimage" --version)"
echo "appimage_version=$version"
echo "$version" | grep -q "specrust 3.2.0 (base Spectacle 6.8.80)"
help="$(APPIMAGE_EXTRACT_AND_RUN=1 "$appimage" --help)"
echo "$help" | grep -q -- "--background"

# Conteúdo extraído: desktop sem D-Bus/Qt, ícone, tessdata e AppRun.
mkdir -p "$work/extract"
( cd "$work/extract" && "$appimage" --appimage-extract >/dev/null )
[ -f "$work/extract/squashfs-root/usr/share/applications/org.specrust.SpecRust.desktop" ]
[ -f "$work/extract/squashfs-root/usr/share/icons/hicolor/512x512/apps/specrust.png" ]
[ -f "$work/extract/squashfs-root/AppRun" ]
[ -f "$work/extract/squashfs-root/usr/lib/libpipewire-0.3.so.0" ]
[ -f "$work/extract/squashfs-root/usr/lib/libxkbcommon.so.0" ]
[ -f "$work/extract/squashfs-root/usr/lib/libxkbcommon-x11.so.0" ]
grep -q "TESSDATA_PREFIX" "$work/extract/squashfs-root/AppRun"
bundled="$(cd "$work/extract/squashfs-root/usr/share/tessdata" 2>/dev/null && ls *.traineddata 2>/dev/null | sed 's/\.traineddata$//' | paste -sd, - || true)"
if [ -n "$bundled" ]; then
    echo "appimage_tessdata_bundled=$bundled"
else
    echo "appimage_tessdata_bundled=none(usa host)"
fi
if grep -qE "libQt6|QML|KQuickImageEditor" "$work/extract/squashfs-root/AppRun"; then
    echo "appimage_gpui_probe=failed(AppRun com resquício Qt)"; exit 1
fi
echo "appimage_contents=desktop+icon+tessdata+AppRun"

mkdir -p "$work/home" "$work/shots"
: > "$work/empty.rc"
APPIMAGE_EXTRACT_AND_RUN=1 SPECRUST_CONFIG="$work/empty.rc" SPECRUST_CAPTURE_FAKE=1 \
    LC_ALL=C LANG=C timeout 25 "$appimage" --background -f \
    -o "$work/shots/fake.png" > "$work/background.log" 2>&1
cat "$work/background.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200" "$work/background.log"
file -b "$work/shots/fake.png" | grep -q "320 x 200"
echo "appimage_background_capture=$(file -b "$work/shots/fake.png")"

APPIMAGE_EXTRACT_AND_RUN=1 GPUI_HEADLESS=1 SPECRUST_CONFIG="$work/empty.rc" \
    SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_PROBE_TIMEOUT_MS=600 \
    timeout 25 "$appimage" --new-instance -f > "$work/viewer.log" 2>&1
cat "$work/viewer.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 .*viewer=true" "$work/viewer.log"
if grep -qE "panicked|Could not find|Failed to load" "$work/viewer.log"; then
    echo "appimage_gpui_probe=failed(runtime)"; exit 1
fi
echo "appimage_headless_viewer=ok"
echo "appimage_gpui_probe=ok"
