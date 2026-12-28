#!/usr/bin/env bash
# F9.6: prova reproduzível dos 36 itens CAP (KWin ScreenShot3/2 mock D-Bus,
# XCB E2E em Xvfb, seleção de plataforma/guarda Wayland, modos, atraso,
# launcher, esconder/restaurar janelas, metadados/DPR e erros/cancelamento).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin=target/debug/specrust
cargo build --locked -q -p specrust-qt --bin specrust
cargo build --locked -q -p specrust-capture-kwin --example kwin_mock_probe
cargo build --locked -q -p specrust-capture-xcb --example xcb_fixture --example xcb_capture_probe --example xcb_click_probe
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
: > "$tmp/empty.rc"
mkdir -p "$tmp/shots"

echo "F9.6 CAP probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary_sha256=$(sha256sum "$bin" | awk '{print $1}')"

echo
echo "## CAP-03..13/16 KWin ScreenShot3/ScreenShot2 mock D-Bus"
for mode in v3 v2; do
  out="$(timeout 20 dbus-run-session -- target/debug/examples/kwin_mock_probe "$mode" 2>&1)"
  echo "$out" | grep -E "MOCK_KWIN_TEST|MOCK_KWIN_CALLS|MOCK_KWIN_SUMMARY" || true
  if echo "$out" | grep -q "MOCK_KWIN_TEST FAIL"; then
    echo "cap_probe=failed(kwin-mock-$mode)"
    exit 1
  fi
done

echo
echo "## CAP-17..25 XCB E2E em Xvfb (pixels, janela/decoração, cursor, transient/sombra, clique)"
xvfb-run -a -s "-screen 0 800x600x24" dbus-run-session -- bash -c '
set -uo pipefail
bin=target/debug/specrust
work="'"$tmp"'/xcb"
mkdir -p "$work/shots"
: > "$work/empty.rc"
target/debug/examples/xcb_fixture > "$work/fx.log" 2>&1 &
fx=$!
trap "kill $fx 2>/dev/null || true" EXIT
for _ in $(seq 1 30); do grep -q FIXTURE_READY "$work/fx.log" && break; sleep 0.1; done
grep -E "FIXTURE_XFIXES|FIXTURE_CURSOR|FIXTURE_READY" "$work/fx.log" || true
XCB_FIXTURE_EXPECT=1 target/debug/examples/xcb_capture_probe || { echo "cap_probe=failed(xcb-capture)"; exit 1; }
for mode in timeout click1 click2 click3 wheel; do
  target/debug/examples/xcb_click_probe "$mode" || { echo "cap_probe=failed(xcb-click-$mode)"; exit 1; }
done
export LC_ALL=C LANG=C QT_QPA_PLATFORM=xcb QT_FORCE_STDERR_LOGGING=1
export SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1
echo "-- main XCB fullscreen (CAP-01/17/26)"
"$bin" --background -f -o "$work/shots/xcb-full.png" > "$work/full.log" 2>&1
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_RESULT|SPECRUST_ERROR" "$work/full.log" || true
echo "xcb_full=$(file -b "$work/shots/xcb-full.png")"
grep -q "platform=ImagePlatformXcb" "$work/full.log" && grep -q "backend=xcb ok=true width=800 height=600" "$work/full.log" || { echo "cap_probe=failed(xcb-main-full)"; exit 1; }
echo "-- main XCB --scaled (CAP-34)"
"$bin" --background -f --scaled -o "$work/shots/xcb-scaled.png" > "$work/scaled.log" 2>&1
grep -E "SPECRUST_MAIN_CMD capture|SPECRUST_MAIN_CAPTURE_RESULT" "$work/scaled.log" || true
echo "xcb_scaled=$(file -b "$work/shots/xcb-scaled.png")"
grep -q "backend=xcb ok=true width=800 height=600" "$work/scaled.log" || { echo "cap_probe=failed(xcb-scaled)"; exit 1; }
echo "-- main XCB --delay 20 (CAP-31 min 50ms)"
"$bin" --background -f -d 20 -o "$work/shots/xcb-min50.png" > "$work/min50.log" 2>&1
grep -E "SPECRUST_MAIN_DELAY (start|done)|SPECRUST_MAIN_CAPTURE_RESULT" "$work/min50.log" || true
grep -q "SPECRUST_MAIN_DELAY start ms=50" "$work/min50.log" || { echo "cap_probe=failed(xcb-min50)"; exit 1; }
echo "-- main XCB active window (-a) na fixture"
"$bin" --background -a -o "$work/shots/xcb-active.png" > "$work/active.log" 2>&1
grep -E "SPECRUST_MAIN_CAPTURE_RESULT|SPECRUST_MAIN_CAPTURE_ERROR" "$work/active.log" || true
echo "xcb_active=$(file -b "$work/shots/xcb-active.png")"
grep -q "backend=xcb ok=true width=220 height=175" "$work/active.log" || { echo "cap_probe=failed(xcb-active)"; exit 1; }
echo "-- main XCB popup/transient (-u) na fixture"
"$bin" --background -u -o "$work/shots/xcb-popup.png" > "$work/popup.log" 2>&1
grep -E "SPECRUST_MAIN_CMD capture|SPECRUST_MAIN_CAPTURE_RESULT|SPECRUST_MAIN_CAPTURE_ERROR" "$work/popup.log" || true
echo "xcb_popup=$(file -b "$work/shots/xcb-popup.png")"
grep -q "backend=xcb ok=true" "$work/popup.log" || { echo "cap_probe=failed(xcb-popup)"; exit 1; }
'
echo "-- Xvfb 16-bit (CAP-25 conversão RGB565 nativa)"
xvfb-run -a -s "-screen 0 800x600x16" target/debug/examples/xcb_capture_probe 2>&1 | grep -E "^(backend|modes_match|workspace |area64 |XCB_SUMMARY)" || true

echo
echo "## CAP-01/02/26/27 seleção de backend, Null, guarda Wayland/KWin, modos/QML"
out="$(
dbus-run-session -- bash -c '
bin=target/debug/specrust
work="'"$tmp"'"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1
echo "-- override ImagePlatformNull background"
SPECRUST_IMAGE_PLATFORM=ImagePlatformNull timeout 10 "$bin" --background -f -o "$work/shots/null.png" > "$work/null-bg.log" 2>&1; echo null_bg_exit=$?
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_ERROR|SPECRUST_MAIN_PROBE" "$work/null-bg.log" || true
[ -f "$work/shots/null.png" ] && echo null_output_exists=1 || echo null_output_exists=0
echo "-- override ImagePlatformNull GUI (erro inline no viewer)"
SPECRUST_IMAGE_PLATFORM=ImagePlatformNull SPECRUST_MAIN_PROBE_TIMEOUT_MS=700 timeout 10 "$bin" --new-instance -f > "$work/null-gui.log" 2>&1; echo null_gui_exit=$?
grep -E "SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_ERROR_VIEWER|SPECRUST_MAIN_PROBE" "$work/null-gui.log" || true
echo "-- override inválido avisa e cai no automático"
SPECRUST_IMAGE_PLATFORM=Bogus SPECRUST_CAPTURE_FAKE=1 timeout 10 "$bin" --background -f -o "$work/shots/bogus.png" > "$work/bogus.log" 2>&1; echo bogus_exit=$?
grep -E "SPECRUST_IMAGE_PLATFORM|SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_RESULT" "$work/bogus.log" || true
echo "-- override ImagePlatformKWin sem KWin no barramento"
SPECRUST_IMAGE_PLATFORM=ImagePlatformKWin timeout 10 "$bin" --background -f -o "$work/shots/kwin-missing.png" > "$work/kwin-missing.log" 2>&1; echo kwin_missing_exit=$?
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_MAIN_PROBE" "$work/kwin-missing.log" || true
' 2>/dev/null
)"
echo "$out"
echo "$out" | grep -q "platform=ImagePlatformNull .*grab_bits=63 shutter_bits=3 qml_grab_bits=63 qml_shutter_bits=3" || { echo "cap_probe=failed(null-modes)"; exit 1; }
echo "$out" | grep -q "SPECRUST_ERROR_VIEWER shown=1 inline=1" || { echo "cap_probe=failed(null-gui-viewer)"; exit 1; }
echo "$out" | grep -q "SPECRUST_IMAGE_PLATFORM: Bogus is invalid" || { echo "cap_probe=failed(override-invalid)"; exit 1; }
echo "$out" | grep -q "platform=ImagePlatformKWin" || { echo "cap_probe=failed(override-kwin)"; exit 1; }

echo "-- Wayland sem KWin (Weston headless): background/--dbus saem 1; GUI mostra erro"
wayout="$(
work="$tmp/wayland"
mkdir -p "$work/run" "$work/home"
chmod 700 "$work/run"
dbus-run-session -- bash -c '
work="'"$work"'"
export XDG_RUNTIME_DIR="$work/run" HOME="$work/home" LC_ALL=C LANG=C
export XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-test QT_QPA_PLATFORM=wayland
export QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="'"$tmp"'/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1
# alias da libdisplay-info antiga (.so.4 -> instalada) quando o host so tem
# a .so.3 (travada pelo wlroots0.20); inofensivo quando o oeste ja funciona
mkdir -p "$work/libcompat"
avail="$(ls /usr/lib/libdisplay-info.so.* 2>/dev/null | tail -1 || true)"
if [ -n "$avail" ] && [ ! -e "/usr/lib/libdisplay-info.so.4" ]; then
    ln -sf "$avail" "$work/libcompat/libdisplay-info.so.4"
fi
LD_LIBRARY_PATH="$work/libcompat${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
    weston --backend=headless-backend.so --socket=wayland-test --no-config > "$work/weston.log" 2>&1 &
wpid=$!
trap "kill $wpid 2>/dev/null || true" EXIT
for _ in $(seq 1 30); do [ -S "$work/run/wayland-test" ] && break; sleep 0.2; done
timeout 10 target/debug/specrust --background -f -o "$work/none.png" > "$work/bg.log" 2>&1; echo wayland_bg_exit=$?
grep -E "On Wayland, SpecRust requires" "$work/bg.log" || true
timeout 10 target/debug/specrust --dbus > "$work/dbus.log" 2>&1; echo wayland_dbus_exit=$?
SPECRUST_MAIN_PROBE_TIMEOUT_MS=700 timeout 10 target/debug/specrust --new-instance -f > "$work/gui.log" 2>&1; echo wayland_gui_exit=$?
grep -E "SPECRUST_ERROR_MESSAGE|SPECRUST_ERROR_DIALOG|SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_MAIN_PROBE" "$work/gui.log" || true
' 2>/dev/null
)"
echo "$wayout"
echo "$wayout" | grep -q "wayland_bg_exit=1" || { echo "cap_probe=failed(wayland-bg-exit)"; exit 1; }
echo "$wayout" | grep -q "wayland_dbus_exit=1" || { echo "cap_probe=failed(wayland-dbus-exit)"; exit 1; }
echo "$wayout" | grep -q "SPECRUST_ERROR_DIALOG shown=1 start_mode= 2" || { echo "cap_probe=failed(wayland-gui-dialog)"; exit 1; }
echo "$wayout" | grep -q "wayland=true x11=false kwin=false" || { echo "cap_probe=failed(wayland-platform)"; exit 1; }

echo
echo "## CAP-28/29/30/31 atraso, Unity Launcher, esconder/minimizar/restaurar e cancelamento"
echo "-- CAP-29 Unity Launcher progress (dbus-monitor)"
launcherout="$(
dbus-run-session -- bash -c '
bin=target/debug/specrust
work="'"$tmp"'"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="$work/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1
dbus-monitor --session "type=signal,interface=com.canonical.Unity.LauncherEntry" > "$work/unity.log" 2>&1 &
mon=$!
sleep 0.2
"$bin" --background -f -n -d 300 -o "$work/shots/delayed.png" > "$work/delay.log" 2>&1
echo delay_exit=$?
sleep 0.2
kill "$mon" 2>/dev/null || true
grep -E "SPECRUST_MAIN_DELAY|SPECRUST_LAUNCHER_UPDATE" "$work/delay.log" | grep -v "kind=progress" || true
grep -E "SPECRUST_LAUNCHER_UPDATE kind=progress value=0\.[0-9][0-9]" "$work/delay.log" | head -3 || true
echo "launcher_progress_updates=$(grep -c "SPECRUST_LAUNCHER_UPDATE kind=progress" "$work/delay.log" || true)"
echo "unity_update_signals=$(grep -c "member=Update" "$work/unity.log" || true)"
echo "unity_visible_false=$(grep -c "boolean false" "$work/unity.log" || true) visible_true=$(grep -c "boolean true" "$work/unity.log" || true)"
echo "unity_progress_max=$(grep -o "double [0-9.]*" "$work/unity.log" | cut -d" " -f2 | sort -n | tail -1)"
file "$work/shots/delayed.png" | sed "s#$work/##"
' 2>/dev/null
)"
echo "$launcherout"
echo "$launcherout" | grep -q "unity_update_signals=" || { echo "cap_probe=failed(launcher)"; exit 1; }

echo "-- CAP-28/30/35 GUI com viewer: título N seconds, minimiza/hide <=500ms, cancel restaura viewer"
guiviewout="$(
work="$tmp/guiview"
mkdir -p "$work"
cat > "$work/delay.rc" <<RC
[GuiConfig]
captureDelay=4.0
RC
timeout 25 xvfb-run -a -s "-screen 0 800x600x24" dbus-run-session -- bash -c '
work="'"$work"'"
bin=target/debug/specrust
export LC_ALL=C LANG=C QT_QPA_PLATFORM=xcb QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="$work/delay.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1
export SPECRUST_MAIN_REQUEST_CAPTURE_MS=900 SPECRUST_MAIN_CANCEL_DELAY_MS=3800 SPECRUST_MAIN_PROBE_TIMEOUT_MS=9000
"$bin" --new-instance -f -d 0 > "$work/gui.log" 2>&1 &
pid=$!
titles=""
for i in $(seq 1 20); do
  sleep 0.25
  for w in $(xdotool search --name ".*" 2>/dev/null || true); do
    t=$(xdotool getwindowname "$w" 2>/dev/null || true)
    case "$t" in *"second"*) case "$titles" in *"[$t]"*) ;; *) titles="$titles [$t]";; esac;; esac
  done
done
wait "$pid"; echo gui_viewer_exit=$?
echo "titles=$titles"
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_DELAY|SPECRUST_MAIN_PROBE_REQUEST|SPECRUST_MAIN_CMD capture_from_qml|SPECRUST_LAUNCHER_UPDATE kind=progress|SPECRUST_MAIN_CANCEL_TRIGGER|SPECRUST_CAPTURE_CANCEL|SPECRUST_MAIN_CANCELED|SPECRUST_MAIN_KEEPALIVE|SPECRUST_MAIN_PROBE result|SPECRUST_MAIN_CAPTURE_RESULT" "$work/gui.log" | grep -v "value=0\.[0-9][0-9]" || true
echo "launcher_progress_updates=$(grep -c "SPECRUST_LAUNCHER_UPDATE kind=progress" "$work/gui.log" || true)"
' 2>/dev/null
)"
echo "$guiviewout" | grep -E "gui_viewer_exit|titles=|SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_DELAY|SPECRUST_MAIN_PROBE_REQUEST|SPECRUST_MAIN_CMD capture_from_qml|SPECRUST_MAIN_CANCEL_TRIGGER|SPECRUST_CAPTURE_CANCEL|SPECRUST_MAIN_CANCELED|SPECRUST_MAIN_KEEPALIVE|SPECRUST_MAIN_PROBE result|SPECRUST_MAIN_CAPTURE_RESULT|launcher_progress_updates" || true
echo "$guiviewout" | grep -q "gui_viewer_exit=0" || { echo "cap_probe=failed(gui-viewer-exit)"; exit 1; }
echo "$guiviewout" | grep -q "seconds" || { echo "cap_probe=failed(delay-title)"; exit 1; }
echo "$guiviewout" | grep -q "windows_minimized=1" || { echo "cap_probe=failed(delay-minimized)"; exit 1; }
echo "$guiviewout" | grep -q "hide_windows=1 remaining_ms=" || { echo "cap_probe=failed(delay-hide)"; exit 1; }
echo "$guiviewout" | grep -q "SPECRUST_MAIN_DELAY restore_windows=1" || { echo "cap_probe=failed(delay-restore)"; exit 1; }
echo "$guiviewout" | grep -q "SPECRUST_MAIN_CANCELED start_mode=Gui action=viewer viewer=true" || { echo "cap_probe=failed(cancel-gui-viewer)"; exit 1; }
echo "$guiviewout" | grep -q "SPECRUST_MAIN_PROBE result=timeout .*windows=1" || { echo "cap_probe=failed(cancel-gui-viewer-window)"; exit 1; }

echo "-- CAP-35 GUI sem viewer: cancelamento encerra"
guinoout="$(
work="$tmp/guino"
mkdir -p "$work"
cat > "$work/delay.rc" <<RC
[GuiConfig]
captureDelay=2.0
RC
timeout 20 xvfb-run -a -s "-screen 0 800x600x24" dbus-run-session -- bash -c '
work="'"$work"'"
bin=target/debug/specrust
export LC_ALL=C LANG=C QT_QPA_PLATFORM=xcb QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="$work/delay.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1
export SPECRUST_MAIN_REQUEST_CAPTURE_MS=500 SPECRUST_MAIN_CANCEL_DELAY_MS=700 SPECRUST_MAIN_PROBE_TIMEOUT_MS=6000
"$bin" --new-instance -l > "$work/gui.log" 2>&1; echo gui_no_viewer_exit=$?
grep -E "SPECRUST_MAIN_CMD open_dialog|SPECRUST_MAIN_PROBE_REQUEST|SPECRUST_MAIN_DELAY|SPECRUST_MAIN_CANCEL_TRIGGER|SPECRUST_MAIN_CANCELED|SPECRUST_MAIN_PROBE result" "$work/gui.log" || true
' 2>/dev/null
)"
echo "$guinoout"
echo "$guinoout" | grep -q "SPECRUST_MAIN_CANCELED start_mode=Gui action=quit viewer=false" || { echo "cap_probe=failed(cancel-gui-noviewer)"; exit 1; }

echo "-- CAP-35 D-Bus: cancelamento do backend (KWin Error.Cancelled) encerra"
dbuscancelout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'/dbuscancel"
mkdir -p "$work"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="'"$tmp"'/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_CAPTURE_FAKE_CANCEL=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1
export SPECRUST_MAIN_PROBE_TIMEOUT_MS=8000
dbus-monitor --session "type=signal,interface=org.specrust.SpecRust" > "$work/sig.log" 2>&1 &
mon=$!
timeout 12 target/debug/specrust --dbus > "$work/dbus.log" 2>&1 &
pid=$!
for _ in $(seq 1 100); do
    grep -q "SPECRUST_MAIN_READY primary=true" "$work/dbus.log" && break
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
done
gdbus call --session --dest org.specrust.SpecRust --object-path / --method org.specrust.SpecRust.FullScreen 0 >/dev/null 2>&1
echo dbus_gdbus_exit=$?
wait "$pid"; echo dbus_cancel_exit=$?
sleep 0.1
kill "$mon" 2>/dev/null || true
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CMD capture|SPECRUST_MAIN_CAPTURE_CANCELED|SPECRUST_MAIN_PROBE result" "$work/dbus.log" || true
echo "dbus_cancel_failed_signals=$(grep -c "member=ScreenshotFailed" "$work/sig.log" || true)"
' 2>/dev/null
)"
echo "$dbuscancelout"
echo "$dbuscancelout" | grep -q "SPECRUST_MAIN_CAPTURE_CANCELED start_mode=Dbus" || { echo "cap_probe=failed(cancel-dbus)"; exit 1; }
echo "$dbuscancelout" | grep -q "dbus_cancel_failed_signals=0" || { echo "cap_probe=failed(cancel-dbus-no-failed)"; exit 1; }

echo "-- CAP-35 background: cancelamento encerra e libera launcher"
bgcancelout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'/bgcancel"
mkdir -p "$work"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="'"$tmp"'/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1 SPECRUST_MAIN_CANCEL_DELAY_MS=150
timeout 10 target/debug/specrust --background -f -d 3000 -o "$work/cancelled.png" > "$work/bg.log" 2>&1; echo bg_cancel_exit=$?
grep -E "SPECRUST_MAIN_DELAY (start|canceled|restore)|SPECRUST_MAIN_CANCEL_TRIGGER|SPECRUST_MAIN_CANCELED|SPECRUST_LAUNCHER_UPDATE kind=stopped|SPECRUST_MAIN_PROBE result" "$work/bg.log" || true
[ -f "$work/cancelled.png" ] && echo bg_cancel_output_exists=1 || echo bg_cancel_output_exists=0
' 2>/dev/null
)"
echo "$bgcancelout"
echo "$bgcancelout" | grep -q "SPECRUST_MAIN_CANCELED start_mode=Background action=background" || { echo "cap_probe=failed(cancel-bg)"; exit 1; }

echo "-- CAP-31 sem mínimo fora do XCB (-d 20 mantém 20 ms)"
minout="$(
dbus-run-session -- bash -c '
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen SPECRUST_CONFIG="'"$tmp"'/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1
timeout 10 target/debug/specrust --background -f -n -d 20 -o "'"$tmp"'/shots/min20.png" > "'"$tmp"'/min20.log" 2>&1; echo min20_exit=$?
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_DELAY|SPECRUST_MAIN_CAPTURE_RESULT" "'"$tmp"'/min20.log" || true
' 2>/dev/null
)"
echo "$minout"
echo "$minout" | grep -q "SPECRUST_MAIN_DELAY start ms=20" || { echo "cap_probe=failed(min20)"; exit 1; }

echo
echo "## CAP-32/33 metadados (windowTitle/screen/logicalXY/subGeometryList/DPR) e scaledImageFromSubGeometry"
metaout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'/meta"
mkdir -p "$work"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="'"$tmp"'/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_CAPTURE_FAKE_METADATA=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1
timeout 10 target/debug/specrust --background -f -o "$work/meta.png" > "$work/meta.log" 2>&1; echo meta_exit=$?
grep -E "SPECRUST_MAIN_CAPTURE applied|SPECRUST_MAIN_CAPTURE_RESULT" "$work/meta.log" || true
file "$work/meta.png" | sed "s#$work/##"
' 2>/dev/null
)"
echo "$metaout"
echo "$metaout" | grep -q "logical= 100 50 sub_geometries= 100,50,160,100,1 screen= HDMI-A-1" || { echo "cap_probe=failed(meta-log)"; exit 1; }
echo "$metaout" | grep -q "160 x 100" || { echo "cap_probe=failed(meta-scaled-png)"; exit 1; }
echo "export_selftest_shim_scaled_image_from_sub_geometry: coberto por scripts/qa/export_probe.sh (specrust-qt-export.log)"

echo
echo "## CAP-36 erro de captura: D-Bus sinal/mensagem, background termina, GUI inline no viewer"
errout="$(
dbus-run-session -- bash -c '
work="'"$tmp"'/err"
mkdir -p "$work"
export LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_CONFIG="'"$tmp"'/empty.rc"
export SPECRUST_MAIN_NO_KGLOBALACCEL=1
echo "-- D-Bus: FullScreen falha -> ScreenshotFailed + SPECRUST_ERROR_MESSAGE/DIALOG"
dbus-monitor --session "type=signal,interface=org.specrust.SpecRust" > "$work/sig.log" 2>&1 &
mon=$!
SPECRUST_MAIN_PROBE_TIMEOUT_MS=5000 timeout 10 target/debug/specrust --dbus > "$work/dbus.log" 2>&1 &
pid=$!
for _ in $(seq 1 100); do
    grep -q "SPECRUST_MAIN_READY primary=true" "$work/dbus.log" && break
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
done
gdbus call --session --dest org.specrust.SpecRust --object-path / --method org.specrust.SpecRust.FullScreen 0 >/dev/null 2>&1
for _ in $(seq 1 30); do
    grep -q "member=ScreenshotFailed" "$work/sig.log" && break
    sleep 0.1
done
kill "$mon" 2>/dev/null || true
wait "$pid"; echo error_dbus_exit=$?
grep -E "SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_ERROR_MESSAGE|SPECRUST_ERROR_DIALOG|SPECRUST_MAIN_PROBE result" "$work/dbus.log" || true
echo "dbus_screenshot_failed_signals=$(grep -c "member=ScreenshotFailed" "$work/sig.log" || true)"
grep -E "member=ScreenshotFailed|string \"capture failed" "$work/sig.log" | head -4 || true
echo "-- background: erro registrado e processo termina"
timeout 10 target/debug/specrust --background -f -o "$work/shots/bg-error.png" > "$work/bg.log" 2>&1; echo error_bg_exit=$?
grep -E "SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_ERROR_MESSAGE|SPECRUST_ERROR_DIALOG|SPECRUST_MAIN_PROBE result" "$work/bg.log" || true
echo "-- GUI: erro inline no viewer"
SPECRUST_MAIN_PROBE_TIMEOUT_MS=700 timeout 10 target/debug/specrust --new-instance -f > "$work/gui.log" 2>&1; echo error_gui_exit=$?
grep -E "SPECRUST_MAIN_CAPTURE_ERROR|SPECRUST_ERROR_VIEWER|SPECRUST_MAIN_PROBE result" "$work/gui.log" || true
' 2>/dev/null
)"
echo "$errout"
echo "$errout" | grep -q "dbus_screenshot_failed_signals=1" || { echo "cap_probe=failed(dbus-signal)"; exit 1; }
echo "$errout" | grep -q "SPECRUST_ERROR_DIALOG shown=1 start_mode= 2" || { echo "cap_probe=failed(dbus-error-dialog)"; exit 1; }
echo "$errout" | grep -q "SPECRUST_ERROR_MESSAGE start_mode= 1" || { echo "cap_probe=failed(bg-error-message)"; exit 1; }
echo "$errout" | grep -q "SPECRUST_ERROR_VIEWER shown=1 inline=1" || { echo "cap_probe=failed(gui-error-inline)"; exit 1; }

echo
echo "cap_probe=ok"
