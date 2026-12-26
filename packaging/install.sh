#!/usr/bin/env bash
# F8.4: instala o pacote spectacle-rs (binário + assets + 58 locales) em
# PREFIX/DESTDIR, separado do pacote C++ `spectacle`.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
prefix="/usr"
destdir=""
binary="$repo_root/target/debug/spectacle"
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
manifest="$root/share/spectacle-rs/install-manifest.txt"
mkdir -p "$root/share/spectacle-rs"
: > "$manifest"
install_file() {
    local src="$1" dst="$2" mode="${3:-0644}"
    install -D -m "$mode" "$src" "$root/$dst"
    printf '%s\t%s\t%s\n' "$(sha256sum "$root/$dst" | awk '{print $1}')" "$mode" "/$dst" >> "$manifest"
}
install_file "$binary" "bin/spectacle" 0755
sed "s|\${KDE_INSTALL_FULL_BINDIR}|$prefix/bin|g" \
    "$repo_root/packaging/desktop/org.kde.spectacle.desktop.cmake" \
    > "$render_tmp/org.kde.spectacle.desktop"
install_file "$render_tmp/org.kde.spectacle.desktop" "share/applications/org.kde.spectacle.desktop"
install_file "$repo_root/packaging/desktop/spectacle.notifyrc" "share/knotifications6/spectacle.notifyrc"
install_file "$repo_root/packaging/desktop/org.kde.spectacle.appdata.xml" "share/metainfo/org.kde.spectacle.appdata.xml"
sed "s|/usr/bin/spectacle|$prefix/bin/spectacle|g" \
    "$repo_root/packaging/dbus/org.kde.spectacle.service" \
    > "$render_tmp/org.kde.spectacle.service"
install_file "$render_tmp/org.kde.spectacle.service" "share/dbus-1/services/org.kde.spectacle.service"
sed "s|@BINDIR@|$prefix/bin|g" \
    "$repo_root/packaging/dbus/app-org.kde.spectacle.service.in" \
    > "$render_tmp/app-org.kde.spectacle.service"
install_file "$render_tmp/app-org.kde.spectacle.service" "lib/systemd/user/app-org.kde.spectacle.service"
install_file "$repo_root/README.md" "share/doc/spectacle-rust/README.md"
install_file "$repo_root/docs/F8-STATUS.md" "share/doc/spectacle-rust/F8-STATUS.md"
install_file "$repo_root/docs/CUTOVER-ROLLBACK.md" "share/doc/spectacle-rust/CUTOVER-ROLLBACK.md"
install_file "$repo_root/CHANGELOG.md" "share/doc/spectacle-rust/CHANGELOG.md"
install_file "$repo_root/LICENSES/GPL-2.0-or-later.txt" "share/licenses/spectacle-rs/GPL-2.0-or-later.txt"
install_file "$repo_root/LICENSES/THIRD-PARTY.md" "share/licenses/spectacle-rs/THIRD-PARTY.md"
install_file "$repo_root/packaging/icons/hicolor/scalable/apps/spectacle.svg" "share/icons/hicolor/scalable/apps/spectacle.svg"
for icon in "$repo_root"/packaging/icons/hicolor/256x256/status/*.webp; do
    install_file "$icon" "share/icons/hicolor/256x256/status/$(basename "$icon")"
done
locale_count=0
for po in "$repo_root"/packaging/locales/*.po; do
    lang="$(basename "$po" .po)"
    mo="$render_tmp/spectacle-$lang.mo"
    msgfmt -o "$mo" "$po"
    install_file "$mo" "share/locale/$lang/LC_MESSAGES/spectacle.mo"
    rm -f "$mo"
    locale_count=$((locale_count + 1))
done
printf 'package=spectacle-rs\nversion=2.0.0 (base Spectacle 6.8.80)\nprefix=%s\nlocales=%s\n' "$prefix" "$locale_count" >> "$manifest"
echo "installed prefix=$prefix root=$root locales=$locale_count files=$(wc -l < "$manifest")"
