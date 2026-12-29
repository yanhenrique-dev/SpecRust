#!/usr/bin/env bash
# Smoke do app Rust puro + GPUI (sem C++/CMake): CLI, captura fake headless e
# abertura/fechamento da janela GPUI em modo headless.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-target/debug/specrust-gpui}"
cargo build --offline -q -p specrust-gpui --bin specrust-gpui
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
: > "$work/c.rc"
version="$("$bin" --version)"
echo "gpui_version=$version"
echo "$version" | grep -q "specrust 3.1.0"
"$bin" --help | grep -q "Usage:"
SPECRUST_CONFIG="$work/c.rc" SPECRUST_CAPTURE_FAKE=1 \
    "$bin" --background -f -o "$work/capture.png" > "$work/bg.log" 2>&1
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200" "$work/bg.log"
test -s "$work/capture.png"
echo "gpui_background_capture=ok"
GPUI_HEADLESS=1 SPECRUST_CONFIG="$work/c.rc" SPECRUST_CAPTURE_FAKE=1 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=500 timeout 15 \
    "$bin" --new-instance -f > "$work/gui.log" 2>&1
echo "gpui_headless_window=ok"
echo "gpui_smoke=ok"
