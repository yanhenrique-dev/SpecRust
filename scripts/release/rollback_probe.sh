#!/usr/bin/env bash
# PKG-11: rollback — instala Rust em prefixo isolado, grava config Rust,
# desinstala Rust e verifica que o C++ 6.8.x instalado e o KConfig continuam
# lendo o mesmo spectaclerc.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cargo build --locked -q -p spectacle-config --example rollback_config_probe
cargo build --locked -q -p spectacle-qt --bin spectacle
cpp_bin=/usr/bin/spectacle
echo "F8.6 rollback probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
cpp_pkg="$(pacman -Q spectacle 2>/dev/null || true)"
echo "cpp_pkg=$cpp_pkg"
cpp_owner="$(pacman -Qoq "$cpp_bin" 2>/dev/null || true)"
echo "cpp_binary_owner=$cpp_owner"
cpp_before="$(sha256sum "$cpp_bin" | awk '{print $1}')"
cpp_version_before="$(QT_QPA_PLATFORM=offscreen LC_ALL=C "$cpp_bin" --version 2>/dev/null | head -1)"
echo "cpp_binary_before=$cpp_before"
echo "cpp_version_before=$cpp_version_before"

# Rust grava config compartilhado (SettingsStore KConfig-compatible).
rust_rc="$work/rust-spectaclerc"
cargo run --locked -q -p spectacle-config --example rollback_config_probe -- "$rust_rc"
capture_delay="$(kreadconfig6 --file "$rust_rc" --group GuiConfig --key captureDelay)"
capture_mode="$(kreadconfig6 --file "$rust_rc" --group GuiConfig --key captureMode)"
auto_save="$(kreadconfig6 --file "$rust_rc" --group General --key autoSaveImage)"
filename="$(kreadconfig6 --file "$rust_rc" --group ImageSave --key imageFilenameTemplate)"
echo "kconfig_reads_rust_config captureDelay=$capture_delay captureMode=$capture_mode autoSaveImage=$auto_save imageFilenameTemplate=$filename"
grep -q '^captureDelay=1.5$' "$rust_rc" && echo "rust_config_has_captureDelay_1.5=1"

# Instala o pacote Rust em prefixo/destdir isolado.
packaging/install.sh --prefix /usr --destdir "$work/root" --binary target/debug/spectacle >/dev/null
rust_version="$("$work/root/usr/bin/spectacle" --version)"
echo "rust_installed_version=$rust_version"
echo "rust_installed_files=$(find "$work/root" -type f | wc -l)"

# Rollback: desinstala o pacote Rust; C++ e spectaclerc permanecem.
packaging/uninstall.sh --prefix /usr --destdir "$work/root" >/dev/null
echo "rust_uninstalled_remaining=$(find "$work/root" -type f | wc -l)"
cpp_after="$(sha256sum "$cpp_bin" | awk '{print $1}')"
cpp_version_after="$(QT_QPA_PLATFORM=offscreen LC_ALL=C "$cpp_bin" --version 2>/dev/null | head -1)"
echo "cpp_binary_after=$cpp_after"
echo "cpp_binary_unchanged=$([ "$cpp_before" = "$cpp_after" ] && echo 1 || echo 0)"
echo "cpp_version_after=$cpp_version_after"
echo "cpp_pkg_after=$(pacman -Q spectacle 2>/dev/null || true)"
echo "rust_config_preserved=$([ -s "$rust_rc" ] && echo 1 || echo 0) bytes=$(stat -c %s "$rust_rc")"
# Releitura do config Rust após o rollback (mesmo KConfig do C++ 6.8.x).
echo "kconfig_after_rollback captureDelay=$(kreadconfig6 --file "$rust_rc" --group GuiConfig --key captureDelay) filename=$(kreadconfig6 --file "$rust_rc" --group ImageSave --key imageFilenameTemplate)"
echo "rollback_probe_done"
