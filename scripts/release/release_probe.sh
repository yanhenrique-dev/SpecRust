#!/usr/bin/env bash
# PKG-10: simula o workflow de release localmente — build travado, SBOM,
# tarball + .deb determinísticos, SHA-256, smoke tests offscreen/X11 (Xvfb)
# do binário instalado em destroot limpo.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
binary="${1:-$repo_root/target/debug/spectacle}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
dist="$work/dist"
mkdir -p "$dist"
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1767225600}"
echo "F8.6 release probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "rustc=$(rustc --version) cargo=$(cargo --version)"
echo "qt=$(qmake6 -query QT_VERSION 2>/dev/null || echo unknown) kf6_coreaddons=$(pacman -Q kcoreaddons 2>/dev/null | awk '{print $2}' || echo unknown)"
echo "cargo_lock_sha256=$(sha256sum Cargo.lock | awk '{print $1}')"
echo "binary_sha256=$(sha256sum "$binary" | awk '{print $1}')"

packaging/build_tarball.sh "$dist" "$binary" >/dev/null
python3 scripts/generate_sbom.py Cargo.lock "$dist/spectacle-rs-2.1.0-sbom.cdx.json"
packaging/build_deb.sh "$dist" "$binary" >/dev/null
python3 - "$dist/spectacle-rs-2.1.0-sbom.cdx.json" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))
print(f"sbom_format={b['bomFormat']} spec={b['specVersion']} components={len(b['components'])}")
PY
( cd "$dist" && sha256sum spectacle-rs-2.1.0-x86_64.tar.gz spectacle-rs_2.1.0_amd64.deb spectacle-rs-2.1.0-sbom.cdx.json > SHA256SUMS && sha256sum -c SHA256SUMS )
echo "dist_files:"
ls -1 "$dist" | sort

# Smoke em destroot limpo (offscreen + X11/Xvfb).
dest="$work/root"
packaging/install.sh --prefix /usr --destdir "$dest" --binary "$binary" >/dev/null
"$dest/usr/bin/spectacle" --version
"$dest/usr/bin/spectacle" --help >/dev/null && echo "help_smoke=ok"
: > "$work/offscreen.rc"
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
    SPECTACLE_CONFIG="$work/offscreen.rc" SPECTACLE_MAIN_PROBE_TIMEOUT_MS=350 \
    timeout 20 "$dest/usr/bin/spectacle" --new-instance -l > "$work/offscreen.log" 2>&1 || true
grep -E "SPECTACLE_MAIN_PROBE" "$work/offscreen.log" | tail -1
grep -q "SPECTACLE_MAIN_PROBE result=timeout .*dialogs=true windows=1" "$work/offscreen.log" \
    && echo "offscreen_smoke=ok" || echo "offscreen_smoke=failed"
if command -v xvfb-run >/dev/null 2>&1; then
    : > "$work/x11.rc"
    LC_ALL=C LANG=C QT_QPA_PLATFORM=xcb QT_FORCE_STDERR_LOGGING=1 \
        SPECTACLE_CONFIG="$work/x11.rc" SPECTACLE_MAIN_PROBE_TIMEOUT_MS=400 \
        timeout 25 xvfb-run -a "$dest/usr/bin/spectacle" --new-instance -l \
        > "$work/x11.log" 2>&1 || true
    grep -E "SPECTACLE_MAIN_PROBE|SPECTACLE_MAIN_CMD" "$work/x11.log" | tail -2
    if grep -q "SPECTACLE_MAIN_PROBE result=timeout .*dialogs=true windows=1" "$work/x11.log"; then
        echo "x11_xvfb_smoke=ok"
    else
        echo "x11_xvfb_smoke=failed"
    fi
else
    echo "x11_xvfb_smoke=blocked(xvfb-run ausente)"
fi
if command -v kwin_wayland >/dev/null 2>&1; then
    echo "wayland_kwin_smoke=available(requer sessão gráfica; rodar em QA)"
else
    echo "wayland_kwin_smoke=blocked(no kwin_wayland neste host; executar em QA Wayland/KWin)"
fi
packaging/uninstall.sh --prefix /usr --destdir "$dest" >/dev/null
echo "remaining_files=$(find "$dest" -type f | wc -l)"
echo "release_probe_done"
