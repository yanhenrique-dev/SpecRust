#!/usr/bin/env bash
# Gera o AppImage do app Rust puro + GPUI (specrust-gpui), sem Qt/KF6/QML/CMake.
# Empacota o binário como `specrust`, desktop/ícones, locales gettext e dados
# opcionais do Tesseract (eng/por), com AppRun próprio para TESSDATA_PREFIX.
#
# Uso: packaging/build_appimage_gpui.sh [out_dir] [binary]
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/release/specrust-gpui}"
version="${SPECRUST_APPIMAGE_VERSION:-3.2.0}"
arch="$(uname -m)"
[ "$arch" = "x86_64" ] || { echo "build_appimage_gpui: arch não suportada: $arch" >&2; exit 1; }
[ -x "$binary" ] || { echo "build_appimage_gpui: binário não encontrado: $binary" >&2; exit 1; }
mkdir -p "$out_dir"

tools_dir="${APPIMAGE_TOOLS_DIR:-}"
if [ -z "$tools_dir" ]; then
    if [ -x /opt/appimage-tools/appimagetool-x86_64.AppImage ]; then
        tools_dir=/opt/appimage-tools
    else
        tools_dir="$repo_root/target/appimage-tools"
    fi
fi
mkdir -p "$tools_dir"
appimagetool="$tools_dir/appimagetool-x86_64.AppImage"
if [ ! -x "$appimagetool" ]; then
    curl -fsSL --retry 3 -o "$appimagetool.part" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
    mv "$appimagetool.part" "$appimagetool"
    chmod +x "$appimagetool"
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/specrust-gpui-appimage.XXXXXX")"
trap 'rm -rf "$work"' EXIT
appdir="$work/SpecRust.AppDir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
    "$appdir/usr/share/icons/hicolor/512x512/apps" \
    "$appdir/usr/share/doc/specrust" "$appdir/usr/share/licenses/specrust" \
    "$appdir/usr/share/locale" "$appdir/usr/share/tessdata"

install -m 0755 "$binary" "$appdir/usr/bin/specrust"
mkdir -p "$appdir/usr/lib"
# Bibliotecas nativas: PipeWire (gravação de janela) e xkbcommon (Wayland/X11).
for lib in libpipewire-0.3.so.0 libspa-0.2.so.0 libxkbcommon.so.0 libxkbcommon-x11.so.0; do
    lib_path="$(ldd "$binary" 2>/dev/null | awk -v name="$lib" '$1 == name { print $3; exit }')"
    [ -n "$lib_path" ] && [ -f "$lib_path" ] && install -m 0644 "$lib_path" "$appdir/usr/lib/$lib"
done
desktop_src="$repo_root/packaging/desktop/org.specrust.SpecRust.gpui.desktop"
install -m 0644 "$desktop_src" "$appdir/org.specrust.SpecRust.desktop"
install -m 0644 "$desktop_src" "$appdir/usr/share/applications/org.specrust.SpecRust.desktop"
icon="$repo_root/packaging/icons/hicolor/512x512/apps/specrust.png"
install -m 0644 "$icon" "$appdir/specrust.png"
install -m 0644 "$icon" "$appdir/usr/share/icons/hicolor/512x512/apps/specrust.png"
install -m 0644 "$repo_root/README.md" "$appdir/usr/share/doc/specrust/README.md"
install -m 0644 "$repo_root/CHANGELOG.md" "$appdir/usr/share/doc/specrust/CHANGELOG.md"
for license in "$repo_root"/LICENSES/*; do
    [ -f "$license" ] && install -m 0644 "$license" "$appdir/usr/share/licenses/specrust/$(basename "$license")"
done

if command -v msgfmt >/dev/null 2>&1; then
    for po in "$repo_root"/packaging/locales/*.po; do
        [ -f "$po" ] || continue
        lang="$(basename "$po" .po)"
        mkdir -p "$appdir/usr/share/locale/$lang/LC_MESSAGES"
        msgfmt -o "$appdir/usr/share/locale/$lang/LC_MESSAGES/specrust.mo" "$po"
    done
fi

# Dados de idioma do Tesseract: usa cache local (tools_dir), depois o sistema
# e, por fim, tenta baixar tessdata_fast; não falha se ausente (OCR usa o
# tessdata do host quando não há dados embutidos).
for lang in eng por; do
    cached="$tools_dir/tessdata_fast_${lang}.traineddata"
    if [ ! -s "$cached" ] && [ ! -f "/usr/share/tessdata/${lang}.traineddata" ] && command -v curl >/dev/null 2>&1; then
        if curl -fsSL --retry 3 -o "$cached.part" \
            "https://github.com/tesseract-ocr/tessdata_fast/raw/main/${lang}.traineddata" 2>/dev/null; then
            mv "$cached.part" "$cached"
        else
            rm -f "$cached.part"
            echo "aviso: falha ao baixar tessdata_fast/$lang; OCR dependerá do host" >&2
        fi
    fi
    if [ -s "$cached" ]; then
        install -m 0644 "$cached" "$appdir/usr/share/tessdata/${lang}.traineddata"
    elif [ -f "/usr/share/tessdata/${lang}.traineddata" ]; then
        install -m 0644 "/usr/share/tessdata/${lang}.traineddata" "$appdir/usr/share/tessdata/${lang}.traineddata"
    fi
done

cat > "$appdir/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$HERE/usr/bin:$PATH"
export XDG_DATA_DIRS="$HERE/usr/share${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
if [ -d "$HERE/usr/share/tessdata" ] && [ -z "${TESSDATA_PREFIX:-}" ]; then
    export TESSDATA_PREFIX="$HERE/usr/share/tessdata"
fi
exec "$HERE/usr/bin/specrust" "$@"
APPRUN
chmod +x "$appdir/AppRun"

out="$out_dir/specrust-${version}-${arch}.AppImage"
rm -f "$out"
export APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}"
ARCH=x86_64 VERSION="$version" "$appimagetool" --no-appstream "$appdir" "$out" \
    > "$work/appimagetool.log" 2>&1 || {
        echo "appimagetool falhou:" >&2
        tail -60 "$work/appimagetool.log" >&2
        exit 1
    }
chmod +x "$out"
( cd "$out_dir" && sha256sum "$(basename "$out")" > "$(basename "$out").sha256" )
echo "appimage=$out"
echo "appimage_bytes=$(stat -c %s "$out")"
cat "$out_dir/$(basename "$out").sha256"
