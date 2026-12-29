#!/usr/bin/env bash
# Suíte de testes do SpecRust (app Rust puro + GPUI).
#
# Grupos:
#   unit   cargo fmt --all --check, clippy -D warnings e cargo test --workspace
#   gpui   smoke, KWin ScreenShot3, overlay de região (KWin/X11/gravação), X11,
#          gravação (tela/região/janela + áudio),
#          D-Bus/instância única, bandeja StatusNotifierItem e AppImage GPUI
#
# Uso:
#   scripts/test_all.sh                    # grupos padrão (unit,gpui)
#   scripts/test_all.sh --groups gpui      # só um grupo
#   scripts/test_all.sh --list
# Variáveis: TEST_ALL_GROUPS, TEST_ALL_LOG_DIR (padrão fixtures/qa/test-all),
#            APPIMAGE_TOOLS_DIR opcional (ex.: /opt/appimage-tools)
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

default_groups="unit,gpui"
groups="${TEST_ALL_GROUPS:-$default_groups}"
log_dir="${TEST_ALL_LOG_DIR:-fixtures/qa/test-all}"
while [ $# -gt 0 ]; do
    case "$1" in
        --groups|--group) groups="$2"; shift 2 ;;
        --groups=*) groups="${1#*=}"; shift ;;
        --log-dir) log_dir="$2"; shift 2 ;;
        --list) echo "grupos: unit gpui"; exit 0 ;;
        -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
        *) echo "argumento desconhecido: $1" >&2; exit 2 ;;
    esac
done
case "$log_dir" in /*) ;; *) log_dir="$repo_root/$log_dir" ;; esac
rm -rf "$log_dir"
mkdir -p "$log_dir"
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
    if grep -qE '=blocked\(|_probe=blocked' "$log" && ! grep -qE '=ok$|=ok |_probe=ok' "$log"; then
        record SKIP "$name" "${dur}s $(grep -m1 -oE 'blocked\([^)]*\)' "$log" || true)"
    elif [ "$rc" -ne 0 ]; then
        record FAIL "$name" "exit=$rc ${dur}s log=$log"
        grep -E "FAIL|ERROR|panicked|Error:" "$log" | tail -8 | sed 's/^/    | /' || true
    elif [ -n "$check" ] && ! grep -qE "$check" "$log"; then
        record FAIL "$name" "check /$check/ ${dur}s log=$log"
        tail -8 "$log" | sed 's/^/    | /' || true
    else
        local extra
        extra="$(grep -m1 -oE 'test result: ok\. [0-9]+ passed|_probe=ok|_smoke=ok' "$log" | tail -1 || true)"
        record PASS "$name" "${dur}s${extra:+ $extra}"
    fi
}

if has_group unit; then
    run_case unit-fmt 180 "" "cargo fmt --all -- --check"
    run_case unit-clippy 900 "" "cargo clippy --workspace --all-targets -- -D warnings"
    run_case unit-test 900 "" "cargo test --workspace --all-targets"
fi

if has_group gpui; then
    run_case gpui-smoke 180 "gpui_smoke=ok" "bash scripts/qa/gpui_smoke.sh"
    run_case gpui-kwin-probe 240 "gpui_kwin_probe=ok" "bash scripts/qa/gpui_kwin_probe.sh"
    run_case gpui-region-probe 240 "gpui_region_probe=ok" "bash scripts/qa/gpui_region_probe.sh"
    run_case gpui-region-record-probe 180 "gpui_region_record_probe=ok" "bash scripts/qa/gpui_region_record_probe.sh"
    run_case gpui-x11-probe 180 "gpui_x11_probe=ok" "bash scripts/qa/gpui_x11_probe.sh"
    run_case gpui-record-probe 300 "gpui_record_probe=ok" "bash scripts/qa/gpui_record_probe.sh"
    run_case gpui-window-record-probe 300 "gpui_window_record_probe=ok" "bash scripts/qa/gpui_window_record_probe.sh"
    run_case gpui-dbus-probe 120 "gpui_dbus_probe=ok" "bash scripts/qa/gpui_dbus_probe.sh"
    run_case gpui-tray-probe 120 "gpui_tray_probe=ok" "bash scripts/qa/gpui_tray_probe.sh"
    run_case gpui-release-build 900 "" "cargo build --release --locked -p specrust-gpui --bin specrust-gpui"
    ai_env=""
    if [ -d /opt/appimage-tools ]; then
        ai_env="env APPIMAGE_TOOLS_DIR=/opt/appimage-tools"
    fi
    run_case gpui-appimage-probe 420 "appimage_gpui_probe=ok" \
        "$ai_env bash scripts/release/appimage_gpui_probe.sh '$repo_root/target/dist' target/release/specrust-gpui"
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
