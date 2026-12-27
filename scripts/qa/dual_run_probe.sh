#!/usr/bin/env bash
# F8.5: dual-run automatizado C++ instalado x Rust (versão/help/config).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
cargo build -p spectacle-qt --bin spectacle >/dev/null 2>&1
cargo build -p spectacle-cli --example cli_probe >/dev/null 2>&1
echo "Dual-run probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "\$ C++ instalado (/usr/bin/spectacle) --version"
QT_QPA_PLATFORM=offscreen LC_ALL=C LANG=C /usr/bin/spectacle --version 2>/dev/null | head -2 || true
echo "\$ Rust (target/debug/spectacle) --version"
target/debug/spectacle --version
echo "\$ cli_probe (help/author/license contra oráculo C++ 6.8.4)"
target/debug/examples/cli_probe | tail -2
echo "\$ config round-trip (mesmo formato KConfig/migrações)"
cargo test -p spectacle-config --quiet 2>&1 | grep -E "test result" | head -1
echo "\$ Rust help smoke"
target/debug/spectacle --help >/dev/null && echo "help_exit=0"
