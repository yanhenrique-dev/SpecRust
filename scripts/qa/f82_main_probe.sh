#!/usr/bin/env bash
# F8.2: probe do binário/main `spectacle` (CLI, instância única/D-Bus,
# encaminhamento de ativação, --new-instance e SettingsDialog/QML).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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

echo
echo "## SYS-15 Unity Launcher progress no atraso (-d) + SYS-22 keepalive"
delayout="$(
dbus-run-session -- bash -c '
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECTACLE_CONFIG="'"$tmp"'/spectaclerc"
export SPECTACLE_CAPTURE_FAKE=1 SPECTACLE_MAIN_NO_KGLOBALACCEL=1
dbus-monitor --session "type=signal,interface=com.canonical.Unity.LauncherEntry" > "'"$tmp"'/unity.log" 2>&1 &
mon=$!
sleep 0.2
'"$bin"' --background -f -d 300 -o "'"$tmp"'/delayed.png" > "'"$tmp"'/delay.log" 2>&1
echo delay_exit=$?
sleep 0.2
kill "$mon" 2>/dev/null || true
grep -E "SPECTACLE_MAIN_|SPECTACLE_LAUNCHER_UPDATE" "'"$tmp"'/delay.log" | grep -v "kind=progress" || true
echo "launcher_progress_updates=$(grep -c "SPECTACLE_LAUNCHER_UPDATE kind=progress" "'"$tmp"'/delay.log" || true)"
grep -E "SPECTACLE_LAUNCHER_UPDATE kind=progress value=0\.[0-9][0-9]" "'"$tmp"'/delay.log" | head -4 || true
file "'"$tmp"'/delayed.png" 2>/dev/null || true
echo "unity_update_signals=$(grep -c "member=Update" "'"$tmp"'/unity.log" || true)"
echo "unity_visible_false=$(grep -c "boolean false" "'"$tmp"'/unity.log" || true) visible_true=$(grep -c "boolean true" "'"$tmp"'/unity.log" || true) progress_max=$(grep -o "double [0-9.]*" "'"$tmp"'/unity.log" | cut -d" " -f2 | sort -n | tail -1)"
grep -E "member=Update|progress-visible|boolean|double" "'"$tmp"'/unity.log" | head -22
' 2>/dev/null
)"
echo "$delayout"

echo
echo "## F8.6 overlay de região com imagem real (captura fake + auto-aceite) e crop/export"
regionout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECTACLE_CONFIG="$work/region.spectaclerc"
export SPECTACLE_CAPTURE_FAKE=1 SPECTACLE_MAIN_NO_KGLOBALACCEL=1
export SPECTACLE_REGION_FAKE_RECT=10,20,120,80 SPECTACLE_MAIN_PROBE_TIMEOUT_MS=900
mkdir -p "$work/region-shots"
cat > "$work/region.spectaclerc" <<RC
[General]
autoSaveImage=true
[ImageSave]
imageSaveLocation=file://$work/region-shots
RC
'"$bin"' -r > "$work/region.log" 2>&1
echo region_exit=$?
grep -E "SPECTACLE_MAIN_CMD capture|SPECTACLE_MAIN_REGION|SPECTACLE_MAIN_CAPTURE_RESULT|CAPTURE_EVENT accepted|SPECTACLE_MAIN_PROBE" "$work/region.log" || true
shot="$(find "$work/region-shots" -name "*.png" | head -1 || true)"
if [ -n "$shot" ]; then
  echo "region_export=$(basename "$shot") $(file -b "$shot")"
fi
' 2>/dev/null
)"
echo "$regionout"

echo
echo "## UID-08 cancelamento do atraso (cancelScreenshot -> main) e UID-24 launchAction=DoNotTakeScreenshot"
uidout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECTACLE_CONFIG="$work/uid.spectaclerc"
export SPECTACLE_CAPTURE_FAKE=1 SPECTACLE_MAIN_NO_KGLOBALACCEL=1
export SPECTACLE_MAIN_CANCEL_DELAY_MS=150
timeout 10 '"$bin"' --background -f -d 3000 -o "$work/cancelled.png" > "$work/cancel.log" 2>&1
echo cancel_exit=$?
grep -E "SPECTACLE_MAIN_DELAY|SPECTACLE_MAIN_CANCEL_TRIGGER|SPECTACLE_CAPTURE_CANCEL|SPECTACLE_LAUNCHER_UPDATE kind=stopped|SPECTACLE_MAIN_PROBE" "$work/cancel.log" || true
if [ -f "$work/cancelled.png" ]; then echo cancel_output_exists=1; else echo cancel_output_exists=0; fi
cat > "$work/launch.spectaclerc" <<RC
[General]
launchAction=DoNotTakeScreenshot
RC
SPECTACLE_CONFIG="$work/launch.spectaclerc" SPECTACLE_MAIN_PROBE_TIMEOUT_MS=500 \
  timeout 10 '"$bin"' --new-instance > "$work/launch.log" 2>&1
echo launch_action_exit=$?
grep -E "SPECTACLE_MAIN_CMD|SPECTACLE_MAIN_PROBE" "$work/launch.log" || true
' 2>/dev/null
)"
echo "$uidout"

echo
echo "## UIV-36 erro de captura em GUI abre DialogPage com mensagem inline"
errviewout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECTACLE_CONFIG="$work/error.spectaclerc"
export SPECTACLE_MAIN_NO_KGLOBALACCEL=1 SPECTACLE_MAIN_PROBE_TIMEOUT_MS=800
unset SPECTACLE_CAPTURE_FAKE
timeout 10 '"$bin"' --new-instance -f > "$work/error.log" 2>&1
echo error_view_exit=$?
grep -E "SPECTACLE_MAIN_CMD capture|SPECTACLE_MAIN_CAPTURE_ERROR|SPECTACLE_ERROR_MESSAGE|SPECTACLE_ERROR_VIEWER|SPECTACLE_MAIN_PROBE" "$work/error.log" || true
' 2>/dev/null
)"
echo "$errviewout"

echo
echo "## REC-05/24: gravação Region via overlay em modo vídeo + ativação durante gravação finaliza"
recout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'"
mkdir -p "$work/rec-shots"
cat > "$work/record.spectaclerc" <<RC
[VideoSave]
videoSaveLocation=file://$work/rec-shots/
videoFilenameTemplate=Screencast_<yyyy><MM><dd>_<HH><mm><ss>
RC
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECTACLE_CONFIG="$work/record.spectaclerc"
export SPECTACLE_RECORD_FAKE=1 SPECTACLE_REGION_FAKE_RECT=10,20,120,80 SPECTACLE_MAIN_NO_KGLOBALACCEL=1
export SPECTACLE_MAIN_PROBE_TIMEOUT_MS=1800
'"$bin"' --dbus > "$work/record-region.log" 2>&1 &
pid=$!
sleep 0.4
gdbus call --session --dest org.kde.Spectacle --object-path / \
  --method org.kde.Spectacle.RecordRegion 0 >/dev/null 2>&1
echo record_region_gdbus_exit=$?
sleep 0.7
timeout 5 '"$bin"' -l > "$work/record-activate.log" 2>&1
echo record_activate_exit=$?
wait "$pid"
echo record_region_exit=$?
grep -E "SPECTACLE_MAIN_CMD start_recording|SPECTACLE_MAIN_CMD finish_recording|RECORDING_EVENT (region requested|region overlay|output path|locker|tray_icon|saved)|CAPTURE_EVENT accepted video recording region|SPECTACLE_MAIN_RECORDING|SPECTACLE_MAIN_KEEPALIVE" "$work/record-region.log" || true
shot="$(find "$work/rec-shots" -name "*.webm" | head -1 || true)"
if [ -n "$shot" ]; then
  echo "record_region_file=$(basename "$shot") size=$(stat -c%s "$shot")"
  echo "record_region_content=$(cat "$shot")"
fi
' 2>/dev/null
)"
echo "$recout"

echo
echo "## REC-32: X11/Null informa que gravação não está disponível no X11"
x11out="$(
xvfb-run -a env LC_ALL=C LANG=C QT_QPA_PLATFORM=xcb QT_FORCE_STDERR_LOGGING=1 \
  SPECTACLE_CONFIG="$tmp/x11-record.spectaclerc" SPECTACLE_MAIN_NO_KGLOBALACCEL=1 \
  SPECTACLE_MAIN_PROBE_TIMEOUT_MS=700 timeout 10 "$bin" --new-instance -R screen 2>&1 \
  | grep -E "RECORDING_EVENT failed|SPECTACLE_ERROR_MESSAGE|SPECTACLE_ERROR_DIALOG|SPECTACLE_MAIN_CMD start_recording|SPECTACLE_MAIN_RECORDING|SPECTACLE_MAIN_PROBE" || true
)"
echo "$x11out"
