#!/usr/bin/env bash
# F9.7: cutover final do pacote Arch em container Arch isolado (pacman real):
# instala C++ 6.8.x -> instala spectacle-rs (provides/conflicts/replaces
# spectacle) -> valida /usr/bin/spectacle Rust 2.1.0 + config preservado ->
# rollback (remove spectacle-rs, reinstala spectacle C++ 6.8.x) e valida que
# binário/hash C++ e spectaclerc sobrevivem.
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
cargo build --locked -q -p spectacle-qt --bin spectacle
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1767225600}"
work="$(mktemp -d)"
chmod 755 "$work"
trap 'rm -rf "$work"' EXIT
echo "F9.7 cutover probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum target/debug/spectacle | awk '{print $1}')"
packaging/build_tarball.sh "$work/dist" target/debug/spectacle >/dev/null
arch="$work/arch"
mkdir -p "$arch/home"
chmod 755 "$arch" "$arch/home"
cp packaging/arch/PKGBUILD "$arch/"
cp "$work/dist"/spectacle-rs-2.1.0-x86_64.tar.gz "$arch/"
chown -R nobody:nobody "$arch"
runuser -u nobody -- env HOME="$arch/home" PATH=/usr/bin:/bin \
    bash -c "cd '$arch' && makepkg -f --nodeps --skipchecksums --noconfirm" \
    > "$work/makepkg.log" 2>&1
pkg="$(ls "$arch"/spectacle-rs-*.pkg.tar.zst)"
echo "arch_pkg=$(basename "$pkg") size=$(stat -c %s "$pkg")"
echo "arch_meta: $(bsdtar -xOf "$pkg" .PKGINFO | grep -E '^(pkgname|pkgver|provides|conflict|replaces) =' | tr '\n' ' ')"
# O nome do pacote inclui epoch (2:2.1.0); copia para caminho sem ':' para o -v do Docker.
cp "$pkg" "$work/spectacle-rs.pkg.tar.zst"
pkg_for_docker="$work/spectacle-rs.pkg.tar.zst"
timeout 240 docker run --rm -v "$pkg_for_docker":/tmp/spectacle-rs.pkg.tar.zst:ro archlinux:latest bash -uo pipefail -c '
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
cat > /tmp/spectaclerc <<RC
[GuiConfig]
captureDelay=1.5
captureMode=ActiveWindow
[General]
autoSaveImage=true
[ImageSave]
imageFilenameTemplate=Cutover_<yyyy><MM><dd>
RC
before_config="$(kreadconfig6 --file /tmp/spectaclerc --group GuiConfig --key captureDelay) mode=$(kreadconfig6 --file /tmp/spectaclerc --group GuiConfig --key captureMode) auto=$(kreadconfig6 --file /tmp/spectaclerc --group General --key autoSaveImage) tpl=$(kreadconfig6 --file /tmp/spectaclerc --group ImageSave --key imageFilenameTemplate)"
echo "config_before=$before_config"
echo "--- cutover: remove C++ spectacle + instala spectacle-rs (provides/conflicts/replaces) ---"
pacman -R --noconfirm spectacle >/tmp/cutover-remove-cpp.log 2>&1
remove_cpp_rc=$?
pacman -U --noconfirm /tmp/spectacle-rs.pkg.tar.zst >/tmp/cutover.log 2>&1
cutover_rc=$?
echo "remove_cpp_rc=$remove_cpp_rc cutover_rc=$cutover_rc"
grep -E "Processing|installing|removing|spectacle" /tmp/cutover.log | tail -15
if [ "$remove_cpp_rc" -ne 0 ] || [ "$cutover_rc" -ne 0 ]; then tail -n 25 /tmp/cutover-remove-cpp.log /tmp/cutover.log; exit 1; fi
post_pkg="$(pacman -Q spectacle-rs 2>&1)"
post_meta="$(pacman -Qi spectacle-rs | grep -E "^(Provides|Conflicts With|Replaces)" | tr "\n" " ")"
post_cpp="$(pacman -Q spectacle 2>&1)"
post_owner="$(pacman -Qoq /usr/bin/spectacle 2>/dev/null)"
post_version="$(QT_QPA_PLATFORM=offscreen LC_ALL=C /usr/bin/spectacle --version 2>/dev/null | head -1)"
after_config="$(kreadconfig6 --file /tmp/spectaclerc --group GuiConfig --key captureDelay) mode=$(kreadconfig6 --file /tmp/spectaclerc --group GuiConfig --key captureMode) auto=$(kreadconfig6 --file /tmp/spectaclerc --group General --key autoSaveImage) tpl=$(kreadconfig6 --file /tmp/spectaclerc --group ImageSave --key imageFilenameTemplate)"
echo "post_pkg=$post_pkg"
echo "post_meta=$post_meta"
echo "post_cpp=$post_cpp"
echo "post_owner=$post_owner"
echo "post_version=$post_version"
echo "config_after_cutover=$after_config"
echo "cutover_provides_removed_cpp=$([ "$post_cpp" = "spectacle-rs 2:2.1.0-1" ] && echo 1 || echo 0)"
echo "cutover_owner_rs=$([ "$post_owner" = "spectacle-rs" ] && echo 1 || echo 0)"
echo "cutover_version_rust=$([ "$post_version" = "spectacle 2.1.0 (base Spectacle 6.8.80)" ] && echo 1 || echo 0)"
echo "cutover_config_preserved=$([ "$before_config" = "$after_config" ] && echo 1 || echo 0)"
echo "--- rollback: pacman -R spectacle-rs && pacman -S spectacle ---"
pacman -R --noconfirm spectacle-rs >/tmp/rollback-remove.log 2>&1
remove_rc=$?
pacman -S --noconfirm spectacle >/tmp/rollback-install.log 2>&1
install_rc=$?
echo "rollback_remove_rc=$remove_rc rollback_install_rc=$install_rc"
rollback_pkg="$(pacman -Q spectacle)"
rollback_owner="$(pacman -Qoq /usr/bin/spectacle)"
rollback_version="$(QT_QPA_PLATFORM=offscreen LC_ALL=C /usr/bin/spectacle --version 2>/dev/null | head -1)"
rollback_sha="$(sha256sum /usr/bin/spectacle | awk "{print \$1}")"
rollback_config="$(kreadconfig6 --file /tmp/spectaclerc --group GuiConfig --key captureDelay) mode=$(kreadconfig6 --file /tmp/spectaclerc --group GuiConfig --key captureMode) auto=$(kreadconfig6 --file /tmp/spectaclerc --group General --key autoSaveImage) tpl=$(kreadconfig6 --file /tmp/spectaclerc --group ImageSave --key imageFilenameTemplate)"
echo "rollback_pkg=$rollback_pkg"
echo "rollback_owner=$rollback_owner"
echo "rollback_version=$rollback_version"
echo "rollback_sha=$rollback_sha"
echo "config_after_rollback=$rollback_config"
echo "rollback_cpp_sha_restored=$([ "$cpp_sha" = "$rollback_sha" ] && echo 1 || echo 0)"
echo "rollback_cpp_version_restored=$([ "$cpp_version" = "$rollback_version" ] && echo 1 || echo 0)"
echo "rollback_config_preserved=$([ "$before_config" = "$rollback_config" ] && echo 1 || echo 0)"
[ "$remove_cpp_rc" -eq 0 ] && [ "$cutover_rc" -eq 0 ]   && [ "$post_cpp" = "spectacle-rs 2:2.1.0-1" ]   && [ "$post_owner" = "spectacle-rs" ]   && [ "$post_version" = "spectacle 2.1.0 (base Spectacle 6.8.80)" ]   && [ "$before_config" = "$after_config" ]   && [ "$remove_rc" -eq 0 ] && [ "$install_rc" -eq 0 ]   && [ "$cpp_sha" = "$rollback_sha" ] && [ "$cpp_version" = "$rollback_version" ]   && [ "$before_config" = "$rollback_config" ]
' 2>&1 | tee "$work/container.log"
grep -q "cutover_rc=0" "$work/container.log"
grep -q "^rollback_remove_rc=0 rollback_install_rc=0" "$work/container.log"
grep -q "^rollback_cpp_sha_restored=1" "$work/container.log"
grep -q "^rollback_cpp_version_restored=1" "$work/container.log"
echo "cutover_probe=ok"
