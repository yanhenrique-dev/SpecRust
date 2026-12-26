#!/usr/bin/env bash
# F8.2: probe do binário/main `spectacle` (CLI, instância única/D-Bus,
# encaminhamento de ativação, --new-instance e SettingsDialog/QML).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"
bin=target/debug/spectacle
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
: > "$tmp/spectaclerc"

cargo build -p spectacle-qt --bin spectacle >/dev/null 2>&1

echo "F8.2 main probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "\$ $bin --version"
"$bin" --version
echo "exit=$?"
echo "\$ $bin --help | head -3"
"$bin" --help | head -3
echo "\$ $bin --bogus (stderr, exit esperado 1)"
set +e
err="$("$bin" --bogus 2>&1)"; code=$?
set -e
echo "$err"
echo "exit=$code"
echo

echo "## D-Bus primário + gdbus OpenWithoutScreenshot + segunda instância -l"
out2="$(
dbus-run-session -- bash -c '
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECTACLE_CONFIG="'"$tmp"'/spectaclerc"
SPECTACLE_MAIN_PROBE_TIMEOUT_MS=600 '"$bin"' --dbus > "'"$tmp"'/primary2.log" 2>&1 &
pid=$!
sleep 0.4
gdbus call --session --dest org.kde.Spectacle --object-path / \
  --method org.kde.Spectacle.OpenWithoutScreenshot >/dev/null 2>&1
echo gdbus_exit=$?
timeout 5 '"$bin"' -l > "'"$tmp"'/second2.log" 2>&1
echo second_exit=$?
wait "$pid"
echo primary_exit=$?
' 2>/dev/null
)"
echo "$out2"
echo "--- primary log (SPECTACLE_*)"
grep -E 'SPECTACLE_' "$tmp/primary2.log" || true
echo "--- second log"
grep -E 'SPECTACLE_' "$tmp/second2.log" || true

echo
echo "## --new-instance independente (sem D-Bus, primary=false)"
debout="$(
dbus-run-session -- bash -c '
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECTACLE_CONFIG="'"$tmp"'/spectaclerc"
SPECTACLE_MAIN_PROBE_TIMEOUT_MS=400 '"$bin"' --new-instance -l > "'"$tmp"'/new-instance.log" 2>&1
echo new_instance_exit=$?
' 2>/dev/null
)"
echo "$debout"
grep -E 'SPECTACLE_' "$tmp/new-instance.log" || true

echo
echo "## F8.3 captura real->viewer (fake capture), export background e gravação fake"
capout="$(
dbus-run-session -- bash -c '
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECTACLE_CONFIG="'"$tmp"'/spectaclerc"
export SPECTACLE_CAPTURE_FAKE=1 SPECTACLE_MAIN_NO_KGLOBALACCEL=1
SPECTACLE_MAIN_PROBE_TIMEOUT_MS=500 '"$bin"' -f > "'"$tmp"'/capture-gui.log" 2>&1
echo capture_gui_exit=$?
grep -E "SPECTACLE_" "'"$tmp"'/capture-gui.log" || true
'"$bin"' --background -f -o "'"$tmp"'/capture-bg.png" > "'"$tmp"'/capture-bg.log" 2>&1
echo capture_bg_exit=$?
grep -E "SPECTACLE_" "'"$tmp"'/capture-bg.log" || true
file "'"$tmp"'/capture-bg.png"
' 2>/dev/null
)"
echo "$capout"

recout="$(
dbus-run-session -- bash -c '
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECTACLE_CONFIG="'"$tmp"'/spectaclerc"
export SPECTACLE_RECORD_FAKE=1 SPECTACLE_MAIN_NO_KGLOBALACCEL=1
SPECTACLE_MAIN_PROBE_TIMEOUT_MS=900 '"$bin"' --dbus > "'"$tmp"'/record.log" 2>&1 &
pid=$!
sleep 0.4
gdbus call --session --dest org.kde.Spectacle --object-path / \
  --method org.kde.Spectacle.RecordScreen 0 >/dev/null 2>&1
echo record_gdbus_exit=$?
wait "$pid"
echo record_primary_exit=$?
grep -E "SPECTACLE_|RECORDING_EVENT" "'"$tmp"'/record.log" || true
' 2>/dev/null
)"
echo "$recout"
