#!/usr/bin/env bash
# Gera tarball genérico do spectacle-rs (binário + assets + locales + SHA-256).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/debug/spectacle}"
version="2.0.0"
arch="$(uname -m)"
name="spectacle-rs-$version-$arch"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out_dir"
"$repo_root/packaging/install.sh" --prefix /usr --destdir "$stage" --binary "$binary" >/dev/null
tar -C "$stage" -czf "$out_dir/$name.tar.gz" .
( cd "$out_dir" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256" )
echo "tarball=$out_dir/$name.tar.gz"
cat "$out_dir/$name.tar.gz.sha256"
