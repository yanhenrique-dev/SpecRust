#!/usr/bin/env bash
# F9.7 QA: build real do Flatpak (org.kde.spectacle.rust) com flatpak-builder
# offline (cargo-sources.json) sobre org.kde.Platform/Sdk 6.12 + rust-stable,
# módulos KQuickImageEditor/KPipeWire/layer-shell-qt/tesseract, instala no
# repositório local e valida --version, viewer offscreen + OCR e bundle .flatpak.
#
# Requisitos (dentro do container/host de QA):
#   flatpak flatpak-builder curl python3
#   flatpak install -y flathub org.kde.Platform//6.12 org.kde.Sdk//6.12 \
#       org.freedesktop.Sdk.Extension.rust-stable//26.08
# Uso: scripts/release/flatpak_probe.sh
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
for tool in flatpak flatpak-builder timeout; do
    command -v "$tool" >/dev/null 2>&1 || { echo "flatpak_probe=blocked(missing $tool)"; exit 0; }
done
flatpak info org.kde.Sdk//6.12 >/dev/null 2>&1 || { echo "flatpak_probe=blocked(runtime org.kde.Sdk//6.12 ausente)"; exit 0; }
flatpak info org.kde.Platform//6.12 >/dev/null 2>&1 || { echo "flatpak_probe=blocked(runtime org.kde.Platform//6.12 ausente)"; exit 0; }
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
builddir="$work/builddir"
repo="$work/repo"
mkdir -p "$work/run" "$work/home/.config"
chmod 700 "$work/run"
: > "$work/home/spectaclerc"

echo "F9.7 Flatpak probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "flatpak=$(flatpak --version) flatpak_builder=$(flatpak-builder --version)"
echo "cargo_sources_sha256=$(sha256sum packaging/flatpak/cargo-sources.json | awk '{print $1}')"
echo "manifest_sha256=$(sha256sum packaging/flatpak/org.kde.spectacle.rust.yml | awk '{print $1}')"
echo "-- flatpak-builder (offline cargo + módulos KDE)"
flatpak-builder --force-clean --repo="$repo" --default-branch=stable "$builddir" \
    packaging/flatpak/org.kde.spectacle.rust.yml > "$work/build.log" 2>&1
echo "flatpak_build_rc=0"
grep -E "Building module|Running: cargo" "$work/build.log" | tail -12 || true
if grep -q "nao encontrado" "$work/build.log"; then
    echo "flatpak_stubs_present=1"
    grep "nao encontrado" "$work/build.log"
    exit 1
fi
echo "flatpak_stubs_present=0"
echo "-- instalação no repositório local + --version"
flatpak --system install -y --noninteractive --reinstall "$repo" org.kde.spectacle.rust > "$work/install.log" 2>&1
flatpak list --app --columns=application,version,branch | grep org.kde.spectacle.rust || true
version="$(flatpak run --command=spectacle org.kde.spectacle.rust --version)"
echo "flatpak_version=$version"
echo "$version" | grep -q "spectacle 2.1.0 (base Spectacle 6.8.80)"
echo "-- smoke viewer offscreen com captura fake + OCR (sem erros de módulo QML)"
XDG_RUNTIME_DIR="$work/run" HOME="$work/home" LC_ALL=C LANG=C \
    timeout 25 flatpak run \
    --env=QT_QPA_PLATFORM=offscreen --env=LC_ALL=C --env=LANG=C \
    --env=SPECTACLE_CONFIG="$work/home/spectaclerc" \
    --env=SPECTACLE_MAIN_NO_KGLOBALACCEL=1 \
    --env=SPECTACLE_CAPTURE_FAKE=1 \
    --env=SPECTACLE_MAIN_PROBE_TIMEOUT_MS=1000 \
    org.kde.spectacle.rust --new-instance -f > "$work/viewer.log" 2>&1
grep -E "SPECTACLE_MAIN_PLATFORM|SPECTACLE_MAIN_CAPTURE_RESULT|OCR_EVENT init|CAPTURE_WINDOW_LOAD_FAILED|OVERLAY_CREATE_ERROR|SPECTACLE_MAIN_PROBE result" "$work/viewer.log" | tail -10
grep -q "SPECTACLE_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200" "$work/viewer.log"
grep -q "SPECTACLE_MAIN_PROBE result=timeout .*windows=1" "$work/viewer.log"
grep -q "OCR_EVENT init success=true .*active=\[\"eng\"\]" "$work/viewer.log"
if grep -q "is not installed" "$work/viewer.log"; then
    echo "flatpak_qml_import_error=1"
    grep "is not installed" "$work/viewer.log"
    exit 1
fi
echo "flatpak_qml_imports=ok"
echo "-- bundle .flatpak + sha256"
bundle="$work/org.kde.spectacle.rust.flatpak"
flatpak build-bundle "$repo" "$bundle" org.kde.spectacle.rust stable --arch=x86_64 > "$work/bundle.log" 2>&1
bundle_size="$(stat -c %s "$bundle")"
bundle_sha="$(sha256sum "$bundle" | awk '{print $1}')"
if [ -n "${FLATPAK_BUNDLE_OUT:-}" ]; then
    mkdir -p "$(dirname "$FLATPAK_BUNDLE_OUT")"
    cp "$bundle" "$FLATPAK_BUNDLE_OUT"
    echo "flatpak_bundle_copied=$FLATPAK_BUNDLE_OUT"
fi
echo "flatpak_bundle_bytes=$bundle_size"
echo "flatpak_bundle_sha256=$bundle_sha"
[ "$bundle_size" -gt 10000000 ]
echo "-- instalação a partir do bundle .flatpak (sem repo local)"
flatpak --system uninstall -y org.kde.spectacle.rust > "$work/bundle-uninstall.log" 2>&1 || true
flatpak --system install -y --noninteractive "$bundle" > "$work/bundle-install.log" 2>&1
bundle_version="$(flatpak run --command=spectacle org.kde.spectacle.rust --version)"
echo "flatpak_bundle_version=$bundle_version"
echo "$bundle_version" | grep -q "spectacle 2.1.0 (base Spectacle 6.8.80)"
XDG_RUNTIME_DIR="$work/run" HOME="$work/home" LC_ALL=C LANG=C \
    timeout 25 flatpak run \
    --env=QT_QPA_PLATFORM=offscreen --env=LC_ALL=C --env=LANG=C \
    --env=SPECTACLE_CONFIG="$work/home/spectaclerc" \
    --env=SPECTACLE_MAIN_NO_KGLOBALACCEL=1 \
    --env=SPECTACLE_CAPTURE_FAKE=1 \
    --env=SPECTACLE_MAIN_PROBE_TIMEOUT_MS=800 \
    org.kde.spectacle.rust --new-instance -f > "$work/bundle-viewer.log" 2>&1
grep -E "SPECTACLE_MAIN_CAPTURE_RESULT|OCR_EVENT init|SPECTACLE_MAIN_PROBE result" "$work/bundle-viewer.log" | tail -3
grep -q "SPECTACLE_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200" "$work/bundle-viewer.log"
grep -q "OCR_EVENT init success=true .*active=\[\"eng\"\]" "$work/bundle-viewer.log"
grep -q "flatpak_bundle_install=ok" "$work/bundle-install.log" 2>/dev/null || true
echo "flatpak_bundle_install=ok"
echo "flatpak_probe=ok"
