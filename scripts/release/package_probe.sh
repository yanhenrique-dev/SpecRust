#!/usr/bin/env bash
# F8.4/F8.6: probe de empacotamento — install/uninstall + smoke QML do binário
# instalado; tarball reprodutível; .deb via ar; pacote Arch real via makepkg.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
binary="${1:-$repo_root/target/debug/specrust}"
work="$(mktemp -d)"
chmod 755 "$work"
trap 'rm -rf "$work"' EXIT
: > "$work/empty.rc"
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1767225600}"

echo "F8.6 package probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$binary" | awk '{print $1}')"
dest="$work/destdir"
packaging/install.sh --prefix /usr --destdir "$dest" --binary "$binary"
echo "total_files=$(find "$dest" -type f | wc -l) locales=$(find "$dest/usr/share/locale" -name specrust.mo | wc -l) icons=$(find "$dest/usr/share/icons" -type f | wc -l) licenses=$(find "$dest/usr/share/licenses/specrust" -type f | wc -l)"
"$dest/usr/bin/specrust" --version
"$dest/usr/bin/specrust" --help >/dev/null && echo "installed_help_exit=0"
# PKG-02: smoke QML/Diálogo com o binário instalado em prefixo isolado.
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
    SPECRUST_CONFIG="$work/installed.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=350 \
    timeout 20 "$dest/usr/bin/specrust" --new-instance -l \
    > "$work/installed-smoke.log" 2>&1 || true
grep -E "SPECRUST_MAIN_READY|SPECRUST_MAIN_CMD|SPECRUST_MAIN_PROBE" "$work/installed-smoke.log" || true
grep -q "SPECRUST_MAIN_PROBE result=timeout" "$work/installed-smoke.log" && echo "installed_qml_smoke=ok"
grep -E '^Exec=' "$dest/usr/share/applications/org.specrust.SpecRust.desktop" | head -10
packaging/uninstall.sh --prefix /usr --destdir "$dest"
echo "remaining_files=$(find "$dest" -type f | wc -l)"

# Tarball determinístico (PKG-07/PKG-01).
packaging/build_tarball.sh "$work/dist1" "$binary" >/dev/null
sleep 0.1
packaging/build_tarball.sh "$work/dist2" "$binary" >/dev/null
tar1="$(sha256sum "$work/dist1"/specrust-3.0.0-*.tar.gz | awk '{print $1}')"
tar2="$(sha256sum "$work/dist2"/specrust-3.0.0-*.tar.gz | awk '{print $1}')"
echo "tarball_1=$tar1"
echo "tarball_2=$tar2"
echo "tarball_reproducible=$([ "$tar1" = "$tar2" ] && echo 1 || echo 0)"
( cd "$work/dist1" && sha256sum -c specrust-3.0.0-*.tar.gz.sha256 )

# PKG-08: .deb real via ar.
packaging/build_deb.sh "$work/deb" "$binary"
deb="$work/deb/specrust_3.0.0_amd64.deb"
echo "deb_members=$(ar t "$deb" | tr '\n' ',' )"
mkdir -p "$work/deb_x"
( cd "$work/deb_x" && ar x "$deb" && tar -xzf control.tar.gz && tar -xzf data.tar.gz )
echo "deb_package=$(grep '^Package:' "$work/deb_x/control" | cut -d' ' -f2) deb_version=$(grep '^Version:' "$work/deb_x/control" | cut -d' ' -f2) deb_arch=$(grep '^Architecture:' "$work/deb_x/control" | cut -d' ' -f2)"
echo "deb_files=$(find "$work/deb_x" -path "$work/deb_x/usr/*" -type f | wc -l) deb_locales=$(find "$work/deb_x/usr/share/locale" -name specrust.mo | wc -l) deb_licenses=$(find "$work/deb_x/usr/share/licenses/specrust" -type f | wc -l)"
"$work/deb_x/usr/bin/specrust" --version

# PKG-06: Arch real via makepkg (roda como nobody, fakeroot).
arch="$work/arch"
mkdir -p "$arch/home"
chmod 755 "$arch" "$arch/home"
cp packaging/arch/PKGBUILD "$arch/"
cp "$work/dist1"/specrust-3.0.0-x86_64.tar.gz "$arch/"
chown -R nobody:nobody "$arch"
if command -v makepkg >/dev/null 2>&1 && command -v runuser >/dev/null 2>&1; then
    set +e
    runuser -u nobody -- env HOME="$arch/home" PATH=/usr/bin:/bin \
        bash -c "cd '$arch' && makepkg -f --nodeps --skipchecksums --noconfirm" \
        > "$work/makepkg.log" 2>&1
    makepkg_status=$?
    set -e
    tail -8 "$work/makepkg.log"
    echo "makepkg_exit=$makepkg_status"
    pkg="$(ls "$arch"/specrust-*.pkg.tar.zst 2>/dev/null | head -1 || true)"
    if [ -n "$pkg" ]; then
        echo "arch_pkg=$pkg size=$(stat -c %s "$pkg")"
        echo "arch_members=$(bsdtar -tf "$pkg" | wc -l) arch_bin=$(bsdtar -tf "$pkg" | grep -c '^usr/bin/specrust$') arch_locales=$(bsdtar -tf "$pkg" | grep -c 'LC_MESSAGES/specrust.mo$') arch_licenses=$(bsdtar -tf "$pkg" | grep -c '^usr/share/licenses/specrust/')"
        mkdir -p "$work/arch_x"
        bsdtar -xf "$pkg" -C "$work/arch_x"
        "$work/arch_x/usr/bin/specrust" --version
        bsdtar -tf "$pkg" | grep -E '^usr/(bin/specrust|share/applications/org.specrust.SpecRust.desktop|share/knotifications6/specrust.notifyrc|lib/systemd/user/app-org.specrust.SpecRust.service)$'
        if [ -n "${PACKAGE_PROBE_OUT:-}" ]; then
            mkdir -p "$PACKAGE_PROBE_OUT"
            # GitHub Actions artifacts/Releases rejeitam ':' no nome do arquivo.
            export_name="$(basename "$pkg" | tr ':' '_')"
            cp "$pkg" "$PACKAGE_PROBE_OUT/$export_name"
            echo "arch_pkg_exported=$PACKAGE_PROBE_OUT/$export_name"
        fi
    fi
else
    echo "makepkg=unavailable"
fi
echo "package_probe_done"
