#!/usr/bin/env bash
# E2E da bandeja StatusNotifierItem do app Rust puro + GPUI:
# registra org.kde.StatusNotifierItem-<pid>-N, expõe Title/IconName e o
# callback Activate envia OpenWithoutScreenshot para a fila IPC do app.
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust-gpui}"
[ -x "$bin" ] || cargo build --offline -q -p specrust-gpui --bin specrust-gpui
for tool in gdbus timeout python3; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_tray_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-tray.XXXXXX")"
pids=()
cleanup() {
    for pid in "${pids[@]:-}"; do
        [ -n "${pid:-}" ] && pkill -P "$pid" 2>/dev/null || true
        [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM
: > "$work/empty.rc"
export LC_ALL=C LANG=C SPECRUST_CONFIG="$work/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1

echo "GPUI tray probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$bin" | awk '{print $1}')"
primary_log="$work/primary.log"
GPUI_HEADLESS=1 SPECRUST_MAIN_PROBE_TIMEOUT_MS=9000 timeout 25 \
    "$bin" --dbus > "$primary_log" 2>&1 &
primary_pid=$!
pids+=("$primary_pid")
for _ in $(seq 1 100); do
    if grep -q "SPECRUST_TRAY_READY" "$primary_log" && grep -q "SPECRUST_MAIN_READY primary=true" "$primary_log"; then
        break
    fi
    sleep 0.1
done
grep -q "SPECRUST_TRAY_READY" "$primary_log" || {
    echo "gpui_tray_probe=failed(tray não iniciou)"; tail -20 "$primary_log"; exit 1; }
grep -q "SPECRUST_MAIN_READY primary=true" "$primary_log"
bus=""
for _ in $(seq 1 50); do
    bus="$(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.ListNames 2>/dev/null | grep -oE 'org\.kde\.StatusNotifierItem-[0-9]+-[0-9]+' | head -1 || true)"
    [ -n "$bus" ] && break
    sleep 0.1
done
[ -n "$bus" ] || { echo "gpui_tray_probe=failed(bus SNI ausente)"; tail -20 "$primary_log"; exit 1; }
echo "tray_bus=$bus"
title="$(gdbus call --session --dest "$bus" --object-path /StatusNotifierItem \
    --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierItem Title)"
echo "tray_title=$title"
echo "$title" | grep -q "SpecRust"
icon="$(gdbus call --session --dest "$bus" --object-path /StatusNotifierItem \
    --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierItem IconName)"
echo "tray_icon=$icon"
echo "$icon" | grep -q "specrust"
gdbus call --session --dest "$bus" --object-path /StatusNotifierItem \
    --method org.kde.StatusNotifierItem.Activate 0 0 >/dev/null
opened=0
for _ in $(seq 1 80); do
    if grep -q "SPECRUST_MAIN_CMD command=OpenDialog" "$primary_log"; then opened=1; break; fi
    sleep 0.1
done
[ "$opened" = 1 ] || {
    echo "gpui_tray_probe=failed(Activate não abriu diálogo)"; tail -20 "$primary_log"; exit 1; }
echo "tray_activate=ok OpenDialog"
kill "$primary_pid" 2>/dev/null || true
wait "$primary_pid" 2>/dev/null || true
echo "gpui_tray_probe=ok"
