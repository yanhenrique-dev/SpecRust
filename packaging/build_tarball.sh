#!/usr/bin/env bash
# Gera tarball genérico reprodutível do spectacle-rs (binário + assets +
# locales + licenças + SHA-256), com mtime/owner normalizados.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_dir="${1:-$repo_root/target/dist}"
binary="${2:-$repo_root/target/debug/spectacle}"
version="2.1.0"
arch="$(uname -m)"
name="spectacle-rs-$version-$arch"
epoch="${SOURCE_DATE_EPOCH:-1767225600}"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out_dir"
"$repo_root/packaging/install.sh" --prefix /usr --destdir "$stage" --binary "$binary" >/dev/null
tar --sort=name --mtime="@$epoch" --owner=0 --group=0 --numeric-owner \
    -C "$stage" -cf - . | gzip -n -9 > "$out_dir/$name.tar.gz"
( cd "$out_dir" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256" )
echo "tarball=$out_dir/$name.tar.gz"
cat "$out_dir/$name.tar.gz.sha256"
