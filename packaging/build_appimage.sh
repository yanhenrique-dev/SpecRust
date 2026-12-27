#!/usr/bin/env bash
# Gera o AppImage autocontido do spectacle-rs (Qt6/KF6 + QML + plugins +
# KPipeWire/KQuickImageEditor/Tesseract) usando linuxdeploy + plugin-qt.
#
# Uso: packaging/build_appimage.sh [out_dir] [binary]
# Requer: qmake6, curl, e (na primeira vez) acesso à rede para baixar
# linuxdeploy/plugin-qt/appimagetool em target/appimage-tools.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/release/spectacle}"
version="2.1.0"
arch="$(uname -m)"
[ "$arch" = "x86_64" ] || { echo "build_appimage: arch não suportada: $arch" >&2; exit 1; }
[ -x "$binary" ] || { echo "build_appimage: binário não encontrado: $binary" >&2; exit 1; }
command -v qmake6 >/dev/null 2>&1 || { echo "build_appimage: qmake6 ausente" >&2; exit 1; }
command -v curl >/dev/null 2>&1 || { echo "build_appimage: curl ausente" >&2; exit 1; }

tools_dir="${APPIMAGE_TOOLS_DIR:-$repo_root/target/appimage-tools}"
mkdir -p "$tools_dir" "$out_dir"
fetch_tool() {
    local name="$1" url="$2"
    if [ ! -s "$tools_dir/$name" ]; then
        echo "baixando $name..."
        curl -fsSL --retry 3 -o "$tools_dir/$name.part" "$url"
        mv "$tools_dir/$name.part" "$tools_dir/$name"
        chmod +x "$tools_dir/$name"
    fi
}
fetch_tool linuxdeploy-x86_64.AppImage \
    "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage"
fetch_tool linuxdeploy-plugin-qt-x86_64.AppImage \
    "https://github.com/linuxdeploy/linuxdeploy-plugin-qt/releases/download/continuous/linuxdeploy-plugin-qt-x86_64.AppImage"
fetch_tool appimagetool-x86_64.AppImage \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
linuxdeploy="$tools_dir/linuxdeploy-x86_64.AppImage"
appimagetool="$tools_dir/appimagetool-x86_64.AppImage"

work="$(mktemp -d "${TMPDIR:-/tmp}/spectacle-appimage.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/tmp"
export TMPDIR="$work/tmp"
appdir="$work/Spectacle.AppDir"
mkdir -p "$appdir"
packaging/install.sh --prefix /usr --destdir "$appdir" --binary "$binary" >/dev/null

# Desktop/ícone na raiz do AppDir + árvore usr/share instalada pelo install.sh.
desktop="$appdir/usr/share/applications/org.kde.spectacle.desktop"
icon="$appdir/usr/share/icons/hicolor/512x512/apps/spectacle.png"
# AppImage resolve Exec pelo AppDir (sem /usr/bin absoluto).
sed -i 's|^Exec=/usr/bin/spectacle|Exec=spectacle|' "$desktop"
cp "$desktop" "$appdir/org.kde.spectacle.desktop"
cp "$icon" "$appdir/spectacle.png"

# Dados opcionais de OCR (eng/pt) para funcionar sem tesseract instalado no host.
tess_dir="$work/tessdata"
mkdir -p "$tess_dir"
for lang in eng por; do
    cached="$tools_dir/tessdata_fast_${lang}.traineddata"
    if [ ! -s "$cached" ]; then
        curl -fsSL --retry 3 -o "$cached.part" \
            "https://github.com/tesseract-ocr/tessdata_fast/raw/main/${lang}.traineddata" || {
            rm -f "$cached.part"
            echo "aviso: falha ao baixar tessdata_fast/$lang; OCR dependerá do sistema" >&2
            continue
        }
        mv "$cached.part" "$cached"
    fi
    cp "$cached" "$tess_dir/${lang}.traineddata"
done

export QMAKE="${QMAKE:-$(command -v qmake6)}"
export QML_SOURCES_PATHS="$repo_root/crates/spectacle-qt/qml"
export EXTRA_QT_PLUGINS="wayland;xcb;platformthemes"
export APPIMAGE_EXTRACT_AND_RUN=1
export NO_STRIP=1
# linuxdeploy/plugin-qt fazem deploy de libs Qt/KF6, plugins e imports QML.
"$linuxdeploy" --appdir "$appdir" \
    --executable "$appdir/usr/bin/spectacle" \
    --desktop-file "$desktop" \
    --icon-file "$icon" \
    --plugin qt > "$work/linuxdeploy.log" 2>&1 || {
        echo "linuxdeploy falhou:" >&2
        grep -vE "Not calling strip on binary" "$work/linuxdeploy.log" | tail -80 >&2
        exit 1
    }

# Plataformas Qt extras (offscreen para testes/headless e wayland para sessões
# Wayland) + plugins de shell/decoração Wayland. O plugin-qt só traz o que foi
# detectado no build (xcb); copiamos os demais do mesmo Qt do host.
qt_plugins_src="/usr/lib/qt6/plugins"
mkdir -p "$appdir/usr/plugins/platforms"
for plugin in libqoffscreen.so libqwayland.so libqminimal.so; do
    if [ -f "$qt_plugins_src/platforms/$plugin" ]; then
        cp -L "$qt_plugins_src/platforms/$plugin" "$appdir/usr/plugins/platforms/"
    fi
done
for pdir in wayland-shell-integration wayland-decoration-client wayland-graphics-integration-client; do
    if [ -d "$qt_plugins_src/$pdir" ] && [ ! -d "$appdir/usr/plugins/$pdir" ]; then
        cp -a "$qt_plugins_src/$pdir" "$appdir/usr/plugins/$pdir"
    fi
done
# Wayland client e libpipewire (dependência direta de libKPipeWireRecord; o
# linuxdeploy a trata como biblioteca de sistema e não copia).
for lib in libwayland-client.so.0 libwayland-egl.so.1 libpipewire-0.3.so.0; do
    if [ -e "/usr/lib/$lib" ] && [ ! -e "$appdir/usr/lib/$lib" ]; then
        cp -L "/usr/lib/$lib" "$appdir/usr/lib/$lib"
    fi
done

# QML/KDE módulos que o scanner do plugin pode não copiar (ex.: Kirigami e
# KQuickImageEditor) — garante as árvores usadas em runtime.
qml_src="/usr/lib/qt6/qml"
mkdir -p "$appdir/usr/qml"
for module in org/kde/kirigami org/kde/kquickimageeditor org/kde/qqc2desktopstyle; do
    if [ -d "$qml_src/$module" ] && [ ! -d "$appdir/usr/qml/$module" ]; then
        mkdir -p "$appdir/usr/qml/$(dirname "$module")"
        cp -a "$qml_src/$module" "$appdir/usr/qml/$module"
    fi
done
# Dependências dos módulos KDE copiados acima (units, style, etc.).
for dep in org/kde/kirigami/units org/kde/kirigami/style org/kde/kirigami/impl; do
    [ -d "$qml_src/$dep" ] && [ ! -d "$appdir/usr/qml/$dep" ] && {
        mkdir -p "$appdir/usr/qml/$(dirname "$dep")"
        cp -a "$qml_src/$dep" "$appdir/usr/qml/$dep"
    }
done

if ls "$tess_dir"/*.traineddata >/dev/null 2>&1; then
    mkdir -p "$appdir/usr/share/tessdata"
    cp "$tess_dir"/*.traineddata "$appdir/usr/share/tessdata/"
fi

# AppRun próprio: aponta libs/QML/plugins/TESSDATA para o AppDir e repassa args.
# (remove antes o symlink AppRun -> usr/bin/spectacle criado pelo linuxdeploy)
rm -f "$appdir/AppRun" "$appdir/AppRun.wrapped" "$appdir/usr/bin/AppRun"
cat > "$appdir/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib:$HERE/usr/lib/x86_64-linux-gnu:$HERE/usr/lib64${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$HERE/usr/bin:$PATH"
export XDG_DATA_DIRS="$HERE/usr/share${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
export QT_PLUGIN_PATH="$HERE/usr/plugins${QT_PLUGIN_PATH:+:$QT_PLUGIN_PATH}"
export QML_IMPORT_PATH="$HERE/usr/qml${QML_IMPORT_PATH:+:$QML_IMPORT_PATH}"
export QML2_IMPORT_PATH="$HERE/usr/qml${QML2_IMPORT_PATH:+:$QML2_IMPORT_PATH}"
if [ -d "$HERE/usr/share/tessdata" ] && [ -z "${TESSDATA_PREFIX:-}" ]; then
    export TESSDATA_PREFIX="$HERE/usr/share/tessdata"
fi
exec "$HERE/usr/bin/spectacle" "$@"
APPRUN
chmod +x "$appdir/AppRun"
# Remove AppRun binário/symlink que o linuxdeploy possa ter deixado em usr/bin.
rm -f "$appdir/usr/bin/AppRun" "$appdir/AppRun.wrapped"

out="$out_dir/spectacle-rs-${version}-${arch}.AppImage"
rm -f "$out"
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
