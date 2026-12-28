#!/usr/bin/env bash
# Coexistência/rollback do pacote Arch `specrust` em container Arch isolado
# (pacman real): instala o C++ 6.8.x (`spectacle`) -> instala `specrust`
# (pacote próprio, sem provides/conflicts: coexiste com o C++) -> valida
# /usr/bin/specrust 3.0.0, /usr/bin/spectacle intacto e specrustrc preservado
# -> remove `specrust` e confirma C++/config intactos.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
if ! command -v docker >/dev/null 2>&1; then
    echo "cutover_probe=blocked(docker ausente; rodar em host com Docker ou Arch descartável)"
    exit 0
fi
if ! command -v makepkg >/dev/null 2>&1 || ! command -v runuser >/dev/null 2>&1; then
    echo "cutover_probe=blocked(makepkg/runuser ausentes; rodar em host Arch)"
    exit 0
fi
cargo build --locked -q -p specrust-qt --bin specrust
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1767225600}"
work="$(mktemp -d)"
chmod 755 "$work"
trap 'rm -rf "$work"' EXIT
echo "specrust coexist/rollback probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum target/debug/specrust | awk '{print $1}')"
packaging/build_tarball.sh "$work/dist" target/debug/specrust >/dev/null
arch="$work/arch"
mkdir -p "$arch/home"
chmod 755 "$arch" "$arch/home"
cp packaging/arch/PKGBUILD "$arch/"
cp "$work/dist"/specrust-3.0.0-x86_64.tar.gz "$arch/"
chown -R nobody:nobody "$arch"
runuser -u nobody -- env HOME="$arch/home" PATH=/usr/bin:/bin \
    bash -c "cd '$arch' && makepkg -f --nodeps --skipchecksums --noconfirm" \
    > "$work/makepkg.log" 2>&1
pkg="$(ls "$arch"/specrust-*.pkg.tar.zst)"
echo "arch_pkg=$(basename "$pkg") size=$(stat -c %s "$pkg")"
echo "arch_meta: $(bsdtar -xOf "$pkg" .PKGINFO | grep -E '^(pkgname|pkgver|provides|conflict|replaces) =' | tr '\n' ' ')"
cp "$pkg" "$work/specrust.pkg.tar.zst"
pkg_for_docker="$work/specrust.pkg.tar.zst"
timeout 240 docker run --rm -v "$pkg_for_docker":/tmp/specrust.pkg.tar.zst:ro archlinux:latest bash -uo pipefail -c '
set +e
pacman -Syu --noconfirm --needed spectacle >/tmp/cpp-install.log 2>&1
cpp_rc=$?
echo "cpp_install_rc=$cpp_rc"
[ "$cpp_rc" -eq 0 ] || { tail -20 /tmp/cpp-install.log; exit 1; }
cpp_pkg="$(pacman -Q spectacle)"
cpp_owner="$(pacman -Qoq /usr/bin/spectacle)"
cpp_version="$(QT_QPA_PLATFORM=offscreen LC_ALL=C /usr/bin/spectacle --version 2>/dev/null | head -1)"
cpp_sha="$(sha256sum /usr/bin/spectacle | awk "{print \$1}")"
echo "cpp_pkg=$cpp_pkg"
echo "cpp_owner=$cpp_owner"
echo "cpp_version=$cpp_version"
echo "cpp_sha=$cpp_sha"
cat > /tmp/specrustrc <<RC
[GuiConfig]
captureDelay=1.5
captureMode=ActiveWindow
[General]
autoSaveImage=true
[ImageSave]
imageFilenameTemplate=Coexist_<yyyy><MM><dd>
RC
before_config="$(kreadconfig6 --file /tmp/specrustrc --group GuiConfig --key captureDelay) mode=$(kreadconfig6 --file /tmp/specrustrc --group GuiConfig --key captureMode) auto=$(kreadconfig6 --file /tmp/specrustrc --group General --key autoSaveImage) tpl=$(kreadconfig6 --file /tmp/specrustrc --group ImageSave --key imageFilenameTemplate)"
echo "config_before=$before_config"
echo "--- instala specrust (coexiste com o C++ spectacle) ---"
pacman -U --noconfirm /tmp/specrust.pkg.tar.zst >/tmp/install-specrust.log 2>&1
install_rc=$?
echo "install_rc=$install_rc"
grep -E "Processing|installing|removing|specrust" /tmp/install-specrust.log | tail -15
if [ "$install_rc" -ne 0 ]; then tail -n 25 /tmp/install-specrust.log; exit 1; fi
post_pkg="$(pacman -Q specrust 2>&1)"
post_cpp="$(pacman -Q spectacle 2>&1)"
post_owner="$(pacman -Qoq /usr/bin/specrust 2>/dev/null)"
post_version="$(QT_QPA_PLATFORM=offscreen LC_ALL=C /usr/bin/specrust --version 2>/dev/null | head -1)"
post_cpp_sha="$(sha256sum /usr/bin/spectacle | awk "{print \$1}")"
after_config="$(kreadconfig6 --file /tmp/specrustrc --group GuiConfig --key captureDelay) mode=$(kreadconfig6 --file /tmp/specrustrc --group GuiConfig --key captureMode) auto=$(kreadconfig6 --file /tmp/specrustrc --group General --key autoSaveImage) tpl=$(kreadconfig6 --file /tmp/specrustrc --group ImageSave --key imageFilenameTemplate)"
echo "post_pkg=$post_pkg"
echo "post_cpp=$post_cpp"
echo "post_owner=$post_owner"
echo "post_version=$post_version"
echo "post_cpp_sha=$post_cpp_sha"
echo "config_after_install=$after_config"
echo "coexist_specrust_installed=$([ "$post_pkg" = "specrust 3.0.0-1" ] && echo 1 || echo 0)"
echo "coexist_cpp_kept=$([ "$post_cpp" = "$cpp_pkg" ] && [ "$post_cpp_sha" = "$cpp_sha" ] && echo 1 || echo 0)"
echo "coexist_owner_specrust=$([ "$post_owner" = "specrust" ] && echo 1 || echo 0)"
echo "coexist_version_specrust=$([ "$post_version" = "specrust 3.0.0 (base Spectacle 6.8.80)" ] && echo 1 || echo 0)"
echo "coexist_config_preserved=$([ "$before_config" = "$after_config" ] && echo 1 || echo 0)"
echo "--- rollback: pacman -R specrust ---"
pacman -R --noconfirm specrust >/tmp/rollback-remove.log 2>&1
remove_rc=$?
echo "rollback_remove_rc=$remove_rc"
rollback_cpp="$(pacman -Q spectacle 2>&1)"
rollback_owner="$(pacman -Qoq /usr/bin/spectacle)"
rollback_sha="$(sha256sum /usr/bin/spectacle | awk "{print \$1}")"
rollback_config="$(kreadconfig6 --file /tmp/specrustrc --group GuiConfig --key captureDelay) mode=$(kreadconfig6 --file /tmp/specrustrc --group GuiConfig --key captureMode) auto=$(kreadconfig6 --file /tmp/specrustrc --group General --key autoSaveImage) tpl=$(kreadconfig6 --file /tmp/specrustrc --group ImageSave --key imageFilenameTemplate)"
echo "rollback_cpp=$rollback_cpp"
echo "rollback_owner=$rollback_owner"
echo "rollback_sha=$rollback_sha"
echo "config_after_rollback=$rollback_config"
echo "rollback_specrust_gone=$([ ! -e /usr/bin/specrust ] && echo 1 || echo 0)"
echo "rollback_cpp_intact=$([ "$rollback_cpp" = "$cpp_pkg" ] && [ "$rollback_sha" = "$cpp_sha" ] && [ "$rollback_owner" = "$cpp_owner" ] && echo 1 || echo 0)"
echo "rollback_config_preserved=$([ "$before_config" = "$rollback_config" ] && echo 1 || echo 0)"
[ "$install_rc" -eq 0 ] && [ "$post_pkg" = "specrust 3.0.0-1" ]   && [ "$post_cpp" = "$cpp_pkg" ] && [ "$post_cpp_sha" = "$cpp_sha" ]   && [ "$post_owner" = "specrust" ]   && [ "$post_version" = "specrust 3.0.0 (base Spectacle 6.8.80)" ]   && [ "$before_config" = "$after_config" ]   && [ "$remove_rc" -eq 0 ]   && [ "$rollback_cpp" = "$cpp_pkg" ] && [ "$rollback_sha" = "$cpp_sha" ] && [ "$rollback_owner" = "$cpp_owner" ]   && [ "$before_config" = "$rollback_config" ]
' 2>&1 | tee "$work/container.log"
grep -q "^install_rc=0" "$work/container.log"
grep -q "^coexist_specrust_installed=1" "$work/container.log"
grep -q "^rollback_config_preserved=1" "$work/container.log"
echo "cutover_probe=ok"
