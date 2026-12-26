#!/usr/bin/env bash
# Remove os arquivos listados no install-manifest.txt do pacote spectacle-rs.
set -euo pipefail
prefix="/usr"
destdir=""
while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) prefix="$2"; shift 2 ;;
        --destdir) destdir="$2"; shift 2 ;;
        *) echo "unknown arg $1" >&2; exit 2 ;;
    esac
done
root="${destdir%/}${prefix}"
manifest="$root/share/spectacle-rs/install-manifest.txt"
[ -f "$manifest" ] || { echo "manifest not found: $manifest" >&2; exit 1; }
removed=0
while IFS=$'\t' read -r _hash _mode path; do
    case "$path" in /*) ;; *) continue ;; esac
    file="$root$path"
    if [ -f "$file" ]; then
        rm -f "$file"
        removed=$((removed + 1))
    fi
done < "$manifest"
rm -f "$manifest"
find "$root" -depth -type d -empty -delete 2>/dev/null || true
echo "uninstalled removed=$removed root=$root"
