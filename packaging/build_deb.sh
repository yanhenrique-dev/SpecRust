#!/usr/bin/env bash
# Gera um pacote .deb (ar: debian-binary + control.tar.gz + data.tar.gz)
# reprodutível com o conteúdo de packaging/install.sh (PKG-08).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/debug/spectacle}"
version="2.1.0"
arch="amd64"
epoch="${SOURCE_DATE_EPOCH:-1767225600}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out_dir" "$work/root" "$work/control"
"$repo_root/packaging/install.sh" --prefix /usr --destdir "$work/root" --binary "$binary" >/dev/null
installed_kb="$(du -sk "$work/root/usr" | awk '{print $1}')"
cat > "$work/control/control" <<EOF
Package: spectacle-rs
Version: 1:$version-1
Section: graphics
Priority: optional
Architecture: $arch
Maintainer: spectacle-rs <spectacle-rs@kde.invalid>
Installed-Size: $installed_kb
Recommends: tesseract-ocr
Description: KDE Spectacle screenshot utility (Rust migration, base 6.8.80)
 Spectacle-compatible screenshot and screen recording utility implemented in
 Rust with a QML/Kirigami frontend. Installed separately from the C++
 spectacle package; includes the desktop file, AppStream metadata, icons,
 58 translations, D-Bus/systemd services and third-party license notices.
EOF
( cd "$work/root" && find . -type f -printf '%P\n' | sort | while IFS= read -r file; do
    printf '%s  %s\n' "$(md5sum "$file" | awk '{print $1}')" "$file"
done ) > "$work/control/md5sums"
( cd "$work/control" && tar --sort=name --mtime="@$epoch" --owner=0 --group=0 --numeric-owner -czf "$work/control.tar.gz" ./control ./md5sums )
( cd "$work/root" && tar --sort=name --mtime="@$epoch" --owner=0 --group=0 --numeric-owner -czf "$work/data.tar.gz" . )
printf '2.0\n' > "$work/debian-binary"
deb="$out_dir/spectacle-rs_${version}_${arch}.deb"
rm -f "$deb"
( cd "$work" && ar -rcD "$deb" debian-binary control.tar.gz data.tar.gz )
( cd "$out_dir" && sha256sum "spectacle-rs_${version}_${arch}.deb" > "spectacle-rs_${version}_${arch}.deb.sha256" )
echo "deb=$deb"
cat "$out_dir/spectacle-rs_${version}_${arch}.deb.sha256"
