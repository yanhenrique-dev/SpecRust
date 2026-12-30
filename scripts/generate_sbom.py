#!/usr/bin/env python3
"""Gera SBOM CycloneDX 1.4 mínimo a partir do Cargo.lock (F8.5)."""
import json, os, re, sys, tomllib
lock = tomllib.load(open(sys.argv[1] if len(sys.argv) > 1 else "Cargo.lock", "rb"))
components = []
for pkg in sorted(lock.get("package", []), key=lambda p: (p.get("name", ""), p.get("version", ""))):
    components.append({
        "type": "library",
        "name": pkg.get("name", ""),
        "version": pkg.get("version", ""),
        "purl": f"pkg:cargo/{pkg.get('name','')}@{pkg.get('version','')}",
        **({"bom-ref": f"{pkg.get('name','')}@{pkg.get('version','')}"} if pkg.get("name") else {}),
    })
bom = {
    "bomFormat": "CycloneDX",
    "specVersion": "1.4",
    "version": 1,
    "metadata": {
        "component": {"type": "application", "name": "specrust", "version": os.environ.get("SPECRUST_SBOM_VERSION", "3.2.0")},
        "tools": [{"vendor": "specrust", "name": "generate_sbom.py", "version": "1"}],
    },
    "components": components,
}
out = sys.argv[2] if len(sys.argv) > 2 else "specrust-sbom.cdx.json"
json.dump(bom, open(out, "w"), indent=2, ensure_ascii=False)
print(f"sbom={out} components={len(components)}")
