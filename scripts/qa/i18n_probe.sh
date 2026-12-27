#!/usr/bin/env bash
# F7.9: compila os 58 catálogos .po -> .mo e executa o selftest de I18N em pt_BR
# com SPECTACLE_LOCALE_DIR apontando para o staging (runtime KI18n).
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
locale_root="$(mktemp -d)"
work="$(mktemp -d)"
trap 'rm -rf "$locale_root" "$work"' EXIT
compiled=0
bad=0
for po in packaging/locales/*.po; do
    lang="$(basename "$po" .po)"
    mkdir -p "$locale_root/$lang/LC_MESSAGES"
    if msgfmt --check -o "$locale_root/$lang/LC_MESSAGES/spectacle.mo" "$po" 2>>"$work/msgfmt.log"; then
        compiled=$((compiled + 1))
    else
        bad=$((bad + 1))
        echo "MSGFFMT_FAIL $lang" >&2
    fi
done
untranslated_pt=$(msgattrib --untranslated packaging/locales/pt_BR.po | grep -c '^msgid "' || true)
untranslated_en=$(msgattrib --untranslated packaging/locales/en.po | grep -c '^msgid "' || true)
echo "i18n_catalogs compiled=$compiled bad=$bad dir=$locale_root untranslated_pt_BR=$untranslated_pt untranslated_en=$untranslated_en"
: > "$work/spectaclerc"
set +e
LC_ALL=pt_BR.UTF-8 LANG=pt_BR.UTF-8 LANGUAGE=pt_BR \
    QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
    SPECTACLE_CONFIG="$work/spectaclerc" \
    SPECTACLE_LOCALE_DIR="$locale_root" \
    timeout 90 target/debug/examples/i18n_probe 2>&1
status=$?
set -e
echo "i18n_probe_exit=$status"
exit $status
