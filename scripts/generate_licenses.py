#!/usr/bin/env python3
"""Gera LICENSES/RUST-CRATES.md a partir de `cargo metadata` (PKG-14)."""
import json, subprocess, sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked"], cwd=root))
pkgs = {}
for pkg in meta["packages"]:
    key = (pkg["name"], pkg["version"])
    if key in pkgs:
        continue
    pkgs[key] = pkg
out = ["# Licenças das crates Rust — spectacle-rs", "",
       "Gerado de `Cargo.lock` + `cargo metadata --locked`. Consulte também o SBOM",
       "CycloneDX (`scripts/generate_sbom.py`).", "",
       "| Crate | Versão | Licença |", "|---|---|---|"]
missing = 0
for (name, version), pkg in sorted(pkgs.items()):
    lic = pkg.get("license") or "UNKNOWN"
    if lic == "UNKNOWN":
        missing += 1
    out.append(f"| {name} | {version} | {lic} |")
dest = root / "LICENSES" / "RUST-CRATES.md"
dest.write_text("\n".join(out) + "\n", encoding="utf-8")
print(f"rust_crates={len(pkgs)} unknown_license={missing} file={dest}")
