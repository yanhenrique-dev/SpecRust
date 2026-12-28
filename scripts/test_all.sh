#!/usr/bin/env bash
# Suíte completa de testes do specrust.
#
# Grupos:
#   unit       cargo fmt --check, clippy -D warnings e cargo test --workspace --all-targets
#   qt         harnesses QML e probes Qt offscreen (settings, export, pages, annotation,
#              ocr, overlay, i18n, sys)
#   cli        CLI, D-Bus/instância única e dual-run Rust x C++
#   scripts    probes de script (main, cap: backends/mocks/XCB/Wayland)
#   kwin       KWin Wayland live (ScreenShot2/3, gravação PipeWire), multi-output e QA env
#   packaging  release probe, pacote Arch/.deb/tarball, rollback e build reproduzível
#   repro      build reproduzível (binário + tarball)
#   appimage   build + smoke do AppImage Qt/QML (offscreen + container limpo opcional)
#   gpui       app Rust puro + GPUI: fmt/clippy/test, smoke, KWin ScreenShot3, X11 e AppImage GPUI
#   release    cutover/rollback Arch via Docker e Flatpak (opcional, fora do padrão)
#
# Uso:
#   scripts/test_all.sh                    # grupos padrão
#   scripts/test_all.sh --groups qt,kwin   # só alguns grupos
#   scripts/test_all.sh --list             # lista grupos e casos
# Variáveis: TEST_ALL_GROUPS, TEST_ALL_LOG_DIR (padrão fixtures/qa/test-all),
#            APPIMAGE_DOCKER_CLEAN=1 para o smoke em container limpo.
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

default_groups="unit,qt,cli,scripts,kwin,packaging,repro,appimage"
groups="${TEST_ALL_GROUPS:-$default_groups}"
log_dir="${TEST_ALL_LOG_DIR:-fixtures/qa/test-all}"
while [ $# -gt 0 ]; do
    case "$1" in
        --groups|--group) groups="$2"; shift 2 ;;
        --groups=*) groups="${1#*=}"; shift ;;
        --log-dir) log_dir="$2"; shift 2 ;;
        --list) echo "grupos: unit qt cli scripts kwin packaging repro appimage gpui release"; exit 0 ;;
        -h|--help) sed -n '2,24p' "$0"; exit 0 ;;
        *) echo "argumento desconhecido: $1" >&2; exit 2 ;;
    esac
done
case "$log_dir" in /*) ;; *) log_dir="$repo_root/$log_dir" ;; esac
rm -rf "$log_dir"
mkdir -p "$log_dir/cfg"
results="$log_dir/results.tsv"
: > "$results"
pass_count=0
fail_count=0
skip_count=0

has_group() {
    case ",$groups," in *",$1,"*) return 0 ;; *) return 1 ;; esac
}

record() { # status name detail
    printf '%-4s %-28s %s\n' "$1" "$2" "$3"
    printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$results"
    case "$1" in
        PASS) pass_count=$((pass_count + 1)) ;;
        FAIL) fail_count=$((fail_count + 1)) ;;
        SKIP) skip_count=$((skip_count + 1)) ;;
    esac
}

# run_case <nome> <timeout_s> <regex_obrigatoria|""> <comando shell>
run_case() {
    local name="$1" timeout_s="$2" check="$3" cmd="$4"
    local log="$log_dir/$name.log"
    local t0 t1 rc dur
    t0="$(date +%s)"
    timeout "$timeout_s" bash -c "$cmd" > "$log" 2>&1
    rc=$?
    t1="$(date +%s)"
    dur=$((t1 - t0))
    if grep -qE '=blocked\(|_probe=blocked|_probe=blocked' "$log" && ! grep -qE '=ok$|=ok |_probe=ok|=done$' "$log"; then
        record SKIP "$name" "${dur}s $(grep -m1 -oE 'blocked\([^)]*\)' "$log" || true)"
    elif [ "$rc" -ne 0 ]; then
        record FAIL "$name" "exit=$rc ${dur}s log=$log"
        grep -E "FAIL|ERROR|panicked|Error:" "$log" | tail -8 | sed 's/^/    | /' || true
    elif [ -n "$check" ] && ! grep -qE "$check" "$log"; then
        record FAIL "$name" "check /$check/ ${dur}s log=$log"
        tail -8 "$log" | sed 's/^/    | /' || true
    else
        local extra=""
        extra="$(grep -m1 -oE 'TEST_RESULT pass=[[:space:]]*[0-9]+ fail=[[:space:]]*[0-9]+|_probe=(ok|done)' "$log" | tail -1 || true)"
        record PASS "$name" "${dur}s${extra:+ $extra}"
    fi
}

# Ambiente offscreen padrão para probes Qt.
qtenv="env LC_ALL=C LANG=C QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1"
cfg_dir="$log_dir/cfg"
for probe in qt-harness-settings qt-harness-selection qt-harness-geometry qt-harness-models \
    qt-settings-dialog qt-export qt-pages qt-annotation qt-ocr; do
    : > "$cfg_dir/$probe.rc"
done

# O selftest OCR assume o cenário de fallback (apenas afr instalado). Para
# ficar independente dos modelos instalados no host, roda com um TESSDATA_PREFIX
# controlado contendo só afr + osd.
tess_ctl="$log_dir/tessdata-afr"
mkdir -p "$tess_ctl"
tess_src=""
for cand in /usr/share/tessdata /usr/share/tesseract-ocr/5/tessdata /usr/share/tesseract-ocr/4.00/tessdata; do
    if [ -f "$cand/afr.traineddata" ]; then tess_src="$cand"; break; fi
done
if [ -n "$tess_src" ]; then
    ln -sf "$tess_src/afr.traineddata" "$tess_ctl/afr.traineddata"
    [ -f "$tess_src/osd.traineddata" ] && ln -sf "$tess_src/osd.traineddata" "$tess_ctl/osd.traineddata"
fi

qt_probe() { # nome timeout check binario [env extra...]
    local name="$1" timeout_s="$2" check="$3"; shift 3
    run_case "$name" "$timeout_s" "$check" \
        "$qtenv SPECRUST_CONFIG='$cfg_dir/$name.rc' timeout $((timeout_s - 10)) $*"
}

if has_group unit; then
    run_case unit-fmt 120 "" "cargo fmt --all -- --check"
    run_case unit-clippy 900 "" "cargo clippy --workspace --all-targets -- -D warnings"
    run_case unit-test 900 "" "cargo test --workspace --all-targets"
fi

need_build=0
for g in qt cli scripts kwin packaging; do has_group "$g" && need_build=1; done
if [ "$need_build" = 1 ]; then
    run_case build-workspace 900 "" "cargo build --locked --workspace --examples --bins"
fi

if has_group qt; then
    qt_probe qt-harness-settings 60 "SETTINGS_TEST_SAVED ok=true" target/debug/examples/qt_bridge_probe SettingsHarness
    qt_probe qt-harness-selection 60 "SELECTION_TEST_RESULT pass=[0-9]+ fail=0" target/debug/examples/qt_bridge_probe SelectionHarness
    qt_probe qt-harness-geometry 60 "GEOMETRY_TEST_RESULT pass=[0-9]+ fail=0" target/debug/examples/qt_bridge_probe GeometryHarness
    qt_probe qt-harness-models 60 "MODELS_TEST_RESULT pass=[0-9]+ fail=0" target/debug/examples/qt_bridge_probe ModelsHarness
    qt_probe qt-settings-dialog 120 "SETTINGS_DIALOG_TEST_RESULT.*fail=[[:space:]]*0" target/debug/examples/settings_probe
    qt_probe qt-export 180 "EXPORT_TEST_RESULT.*fail=[[:space:]]*0" target/debug/examples/export_probe
    qt_probe qt-pages 180 "PAGES_TEST_RESULT.*fail=[[:space:]]*0" target/debug/examples/pages_probe
    qt_probe qt-annotation 180 "ANNOTATION_TEST_RESULT.*fail=[[:space:]]*0" target/debug/examples/annotation_probe
    if [ -n "$tess_src" ]; then
        run_case qt-ocr 180 "OCR_TEST_RESULT.*fail=[[:space:]]*0" \
            "$qtenv TESSDATA_PREFIX='$tess_ctl' SPECRUST_CONFIG='$cfg_dir/qt-ocr.rc' timeout 170 target/debug/examples/ocr_probe"
    else
        record SKIP qt-ocr "0s afr.traineddata ausente"
    fi
    run_case qt-overlay 180 "OVERLAY_TEST_RESULT.*fail=[[:space:]]*0" "bash scripts/qa/overlay_probe.sh"
    run_case qt-i18n 180 "I18N_TEST_RESULT.*fail=[[:space:]]*0" "bash scripts/qa/i18n_probe.sh"
    run_case qt-sys 120 "SYS_TEST_RESULT.*fail=[[:space:]]*0" "bash scripts/qa/sys_probe.sh"
fi

if has_group cli; then
    run_case cli-probe 60 "CLI_TEST_RESULT pass=[0-9]+ fail=0" "LC_ALL=C LANG=C target/debug/examples/cli_probe"
    run_case ipc-probe 90 "IPC_TEST_RESULT pass=[0-9]+ fail=0" "dbus-run-session -- env LC_ALL=C LANG=C target/debug/examples/ipc_probe"
    run_case dual-run 120 "help_exit=0" "bash scripts/qa/dual_run_probe.sh"
fi

if has_group scripts; then
    run_case main-probe 180 "SPECRUST_MAIN_PROBE result=timeout" "bash scripts/qa/f82_main_probe.sh"
    run_case cap-probe 300 "cap_probe=ok" "bash scripts/qa/cap_probe.sh"
fi

if has_group kwin; then
    : > "$cfg_dir/kwin.rc"
    if [ -z "${KWIN_WAYLAND_BIN:-}" ] && [ -x /opt/kwin-master/bin/kwin_wayland ]; then
        export KWIN_WAYLAND_BIN=/opt/kwin-master/bin/kwin_wayland
        export KWIN_PLUGIN_PATH=/opt/kwin-master/lib/plugins
    fi
    run_case kwin-live 300 "kwin_live_probe_done" "bash scripts/qa/kwin_live_probe.sh target/debug/specrust"
    run_case kwin-multioutput 180 "kwin_multioutput_probe=ok" "bash scripts/qa/kwin_multioutput_probe.sh target/debug/specrust"
    if [ -x /opt/kwin-master/bin/kwin_wayland ] || [ -n "${KWIN_WAYLAND_BIN:-}" ]; then
        run_case qa-env-probe 420 "qa_env_probe=ok" "bash scripts/qa/qa_env_probe.sh target/debug/specrust"
    else
        record SKIP qa-env-probe "0s KWin master ausente (rodar scripts/qa/qa_env_setup.sh)"
    fi
fi

if has_group packaging; then
    run_case release-probe 150 "release_probe_done" "bash scripts/release/release_probe.sh target/debug/specrust"
    run_case package-probe 180 "package_probe_done" "bash scripts/release/package_probe.sh target/debug/specrust"
    if [ -x /usr/bin/spectacle ] && command -v pacman >/dev/null 2>&1; then
        run_case rollback-probe 150 "rollback_probe_done" "bash scripts/release/rollback_probe.sh target/debug/specrust"
    else
        record SKIP rollback-probe "0s KDE Spectacle C++/pacman ausentes"
    fi
fi

if has_group repro; then
    run_case reproducible-build 900 "reproducible_result binary=1 tarball=1" \
        "bash scripts/release/reproducible_build.sh"
fi

if has_group appimage; then
    run_case build-release 900 "" "cargo build --release --locked -p specrust-qt --bin specrust"
    ai_env=""
    if [ -d /opt/appimage-tools ]; then
        ai_env="env APPIMAGE_TOOLS_DIR=/opt/appimage-tools"
    fi
    run_case appimage-probe 420 "appimage_probe=ok" \
        "$ai_env bash scripts/release/appimage_probe.sh '$repo_root/target/dist' target/release/specrust"
fi

if has_group gpui; then
    run_case gpui-unit 600 "test result: ok" \
        "cargo fmt -p specrust-gpui -p specrust-ocr -- --check && cargo clippy --offline -p specrust-gpui --all-targets -- -D warnings && cargo test --offline -p specrust-gpui"
    run_case gpui-smoke 180 "gpui_smoke=ok" "bash scripts/qa/gpui_smoke.sh"
    run_case gpui-kwin-probe 240 "gpui_kwin_probe=ok" "bash scripts/qa/gpui_kwin_probe.sh"
    run_case gpui-x11-probe 180 "gpui_x11_probe=ok" "bash scripts/qa/gpui_x11_probe.sh"
    run_case gpui-record-probe 300 "gpui_record_probe=ok" "bash scripts/qa/gpui_record_probe.sh"
    run_case gpui-window-record-probe 300 "gpui_window_record_probe=ok" "bash scripts/qa/gpui_window_record_probe.sh"
    run_case gpui-dbus-probe 120 "gpui_dbus_probe=ok" "bash scripts/qa/gpui_dbus_probe.sh"
    run_case gpui-tray-probe 120 "gpui_tray_probe=ok" "bash scripts/qa/gpui_tray_probe.sh"
    run_case gpui-release-build 900 "" "cargo build --release --locked --offline -p specrust-gpui --bin specrust-gpui"
    gpui_ai_env=""
    if [ -d /opt/appimage-tools ]; then
        gpui_ai_env="env APPIMAGE_TOOLS_DIR=/opt/appimage-tools"
    fi
    run_case gpui-appimage-probe 420 "appimage_gpui_probe=ok" \
        "$gpui_ai_env bash scripts/release/appimage_gpui_probe.sh '$repo_root/target/dist' target/release/specrust-gpui"
fi

if has_group release; then
    run_case cutover-probe 600 "cutover_probe=ok" "bash scripts/release/cutover_probe.sh"
    if command -v flatpak >/dev/null 2>&1 && command -v flatpak-builder >/dev/null 2>&1; then
        run_case flatpak-probe 1500 "flatpak_probe=ok" "bash scripts/release/flatpak_probe.sh"
    else
        record SKIP flatpak-probe "0s flatpak/flatpak-builder ausentes"
    fi
fi

echo
echo "=== Resumo (logs em $log_dir) ==="
column -t -s $'\t' "$results" 2>/dev/null || cat "$results"
total=$((pass_count + fail_count + skip_count))
echo "test_all total=$total pass=$pass_count fail=$fail_count skip=$skip_count groups=$groups"
if [ "$fail_count" -eq 0 ]; then
    echo "test_all=ok"
    exit 0
fi
echo "test_all=failed"
exit 1
