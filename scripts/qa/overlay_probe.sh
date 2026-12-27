#!/usr/bin/env bash
# F9.1: probe do overlay de região (OVL) com config limpa + validação dos
# atalhos Nova captura (Ctrl+N) e Ajuda (F1) registrados no log.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
cargo build --locked -q -p spectacle-qt --example overlay_probe
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
: > "$work/spectaclerc"
set +e
LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
    SPECTACLE_CONFIG="$work/spectaclerc" timeout 90 target/debug/examples/overlay_probe \
    > "$work/overlay.log" 2>&1
status=$?
set -e
cat "$work/overlay.log"
if ! grep -q "SPECTACLE_CAPTURE_REQUEST mode=" "$work/overlay.log"; then
    echo "overlay_probe_missing_new_screenshot_shortcut" >&2
    status=1
fi
if ! grep -q "HELP_MENU_ACTION kind=1 handbook" "$work/overlay.log"; then
    echo "overlay_probe_missing_help_shortcut" >&2
    status=1
fi
exit $status
