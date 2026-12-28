#!/usr/bin/env bash
# F8.4: instala o pacote specrust (binário + assets + 58 locales) em
# PREFIX/DESTDIR, separado do pacote C++ `spectacle`.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
prefix="/usr"
destdir=""
binary="$repo_root/target/debug/specrust"
while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) prefix="$2"; shift 2 ;;
        --destdir) destdir="$2"; shift 2 ;;
        --binary) binary="$2"; shift 2 ;;
        *) echo "unknown arg $1" >&2; exit 2 ;;
    esac
done
[ -x "$binary" ] || { echo "binary not found: $binary" >&2; exit 1; }
root="${destdir%/}${prefix}"
render_tmp="$(mktemp -d)"
trap 'rm -rf "$render_tmp"' EXIT
manifest="$root/share/specrust/install-manifest.txt"
mkdir -p "$root/share/specrust"
: > "$manifest"
install_file() {
    local src="$1" dst="$2" mode="${3:-0644}"
    install -D -m "$mode" "$src" "$root/$dst"
    printf '%s\t%s\t%s\n' "$(sha256sum "$root/$dst" | awk '{print $1}')" "$mode" "/$dst" >> "$manifest"
}
install_file "$binary" "bin/specrust" 0755
sed "s|\${KDE_INSTALL_FULL_BINDIR}|$prefix/bin|g" \
    "$repo_root/packaging/desktop/org.specrust.SpecRust.desktop.cmake" \
    > "$render_tmp/org.specrust.SpecRust.desktop"
install_file "$render_tmp/org.specrust.SpecRust.desktop" "share/applications/org.specrust.SpecRust.desktop"
install_file "$repo_root/packaging/desktop/specrust.notifyrc" "share/knotifications6/specrust.notifyrc"
install_file "$repo_root/packaging/desktop/org.specrust.SpecRust.appdata.xml" "share/metainfo/org.specrust.SpecRust.appdata.xml"
sed "s|/usr/bin/specrust|$prefix/bin/specrust|g" \
    "$repo_root/packaging/dbus/org.specrust.SpecRust.service" \
    > "$render_tmp/org.specrust.SpecRust.service"
install_file "$render_tmp/org.specrust.SpecRust.service" "share/dbus-1/services/org.specrust.SpecRust.service"
sed "s|@BINDIR@|$prefix/bin|g" \
    "$repo_root/packaging/dbus/app-org.specrust.SpecRust.service.in" \
    > "$render_tmp/app-org.specrust.SpecRust.service"
install_file "$render_tmp/app-org.specrust.SpecRust.service" "lib/systemd/user/app-org.specrust.SpecRust.service"
install_file "$repo_root/README.md" "share/doc/specrust/README.md"
install_file "$repo_root/CHANGELOG.md" "share/doc/specrust/CHANGELOG.md"
for license in "$repo_root"/LICENSES/*; do
    install_file "$license" "share/licenses/specrust/$(basename "$license")"
done
for icon in "$repo_root"/packaging/icons/hicolor/*/apps/specrust.png; do
    rel="${icon#"$repo_root/packaging/icons/"}"
    install_file "$icon" "share/icons/$rel"
done
for icon in "$repo_root"/packaging/icons/hicolor/256x256/status/*.webp; do
    install_file "$icon" "share/icons/hicolor/256x256/status/$(basename "$icon")"
done
locale_count=0
for po in "$repo_root"/packaging/locales/*.po; do
    lang="$(basename "$po" .po)"
    mo="$render_tmp/specrust-$lang.mo"
    msgfmt -o "$mo" "$po"
    install_file "$mo" "share/locale/$lang/LC_MESSAGES/specrust.mo"
    rm -f "$mo"
    locale_count=$((locale_count + 1))
done
printf 'package=specrust\nversion=2.1.0 (base Spectacle 6.8.80)\nprefix=%s\nlocales=%s\n' "$prefix" "$locale_count" >> "$manifest"
echo "installed prefix=$prefix root=$root locales=$locale_count files=$(wc -l < "$manifest")"
