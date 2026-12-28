#!/usr/bin/env bash
# F7.11: probe SYS-16/17/19/21/23 (sessão, activation token, fallback Breeze,
# categoria de log SPECRUST_LOG e ausência de window icon).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
: > "$work/specrustrc"
mkdir -p "$work/home/.local/share/icons"
cp -r packaging/icons/hicolor "$work/home/.local/share/icons/"
if [ -f /usr/share/icons/hicolor/index.theme ]; then
    cp /usr/share/icons/hicolor/index.theme "$work/home/.local/share/icons/hicolor/"
fi
set +e
HOME="$work/home" XDG_DATA_HOME="$work/home/.local/share" \
    LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
    SPECRUST_CONFIG="$work/specrustrc" SPECRUST_LOG=debug \
    timeout 60 target/debug/examples/sys_probe 2>&1
status=$?
set -e
echo "sys_probe_exit=$status"
exit $status
