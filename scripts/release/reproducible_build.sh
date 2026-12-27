#!/usr/bin/env bash
# PKG-01: build reprodutível com toolchain fixa e Cargo.lock versionado.
# Reconstrói o binário e o tarball duas vezes com SOURCE_DATE_EPOCH fixo e
# compara SHA-256.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1767225600}"
export CARGO_TARGET_DIR="$repo_root/target/repro"
export RUSTFLAGS="--remap-path-prefix=$repo_root=/build/spectacle-rs ${RUSTFLAGS:-}"
export CARGO_INCREMENTAL=0
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "reproducible_build epoch=$SOURCE_DATE_EPOCH"
echo "rustc=$(rustc --version 2>/dev/null || rustc --version)"
echo "cargo=$(cargo --version 2>/dev/null || cargo --version)"
if command -v qmake6 >/dev/null 2>&1; then
    echo "qt=$(qmake6 -query QT_VERSION 2>/dev/null || true)"
fi
if command -v pacman >/dev/null 2>&1; then
    pacman -Q qt6-base kconfig ki18n kio knotifications kquickimageeditor tesseract 2>/dev/null || true
fi
if [ -n "${SPECTACLE_EXTRA_BUILD_INFO:-}" ]; then
    echo "$SPECTACLE_EXTRA_BUILD_INFO"
fi
git ls-files --error-unmatch Cargo.lock rust-toolchain.toml >/dev/null
echo "cargo_lock_versioned=1 toolchain=$(grep '^channel' rust-toolchain.toml | cut -d'"' -f2)"

build_once() {
    cargo build --locked -p spectacle-qt --bin spectacle >/dev/null
    sha256sum "$CARGO_TARGET_DIR/debug/spectacle" | awk '{print $1}'
}

rm -rf "$CARGO_TARGET_DIR"
hash1="$(build_once)"
echo "binary_hash_1=$hash1"
# Força recompilação dos crates do workspace mantendo as dependências em cache.
cargo clean --target-dir "$CARGO_TARGET_DIR" -p spectacle-qt -p spectacle-app >/dev/null 2>&1 || true
rm -f "$CARGO_TARGET_DIR/debug/spectacle"
hash2="$(build_once)"
echo "binary_hash_2=$hash2"
binary_repro=0
[ "$hash1" = "$hash2" ] && binary_repro=1
echo "binary_reproducible=$binary_repro"

mkdir -p "$work/dist1" "$work/dist2"
packaging/build_tarball.sh "$work/dist1" "$CARGO_TARGET_DIR/debug/spectacle" >/dev/null
packaging/build_tarball.sh "$work/dist2" "$CARGO_TARGET_DIR/debug/spectacle" >/dev/null
tar1="$(sha256sum "$work/dist1"/spectacle-rs-2.1.0-*.tar.gz | awk '{print $1}')"
tar2="$(sha256sum "$work/dist2"/spectacle-rs-2.1.0-*.tar.gz | awk '{print $1}')"
echo "tarball_hash_1=$tar1"
echo "tarball_hash_2=$tar2"
tarball_repro=0
[ "$tar1" = "$tar2" ] && tarball_repro=1
echo "tarball_reproducible=$tarball_repro"
echo "reproducible_result binary=$binary_repro tarball=$tarball_repro"
[ "$binary_repro" = 1 ] && [ "$tarball_repro" = 1 ]
