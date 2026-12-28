#!/usr/bin/env bash
# Exporta os catálogos gettext instalados do KDE Spectacle (base upstream) para o domínio specrust
# para packaging/locales/<lang>.po. Locales sem mensagens (ex.: ga) recebem um
# cabeçalho PO válido; en.po é o catálogo fonte (cabeçalho) para fechar os 58
# arquivos do snapshot.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$repo_root/packaging/locales}"
mkdir -p "$out"

header() {
    local lang="$1"
    cat <<EOF
msgid ""
msgstr ""
"Project-Id-Version: specrust\n"
"Report-Msgid-Bugs-To: https://bugs.kde.org\n"
"Language: $lang\n"
"MIME-Version: 1.0\n"
"Content-Type: text/plain; charset=UTF-8\n"
"Content-Transfer-Encoding: 8bit\n"
"Plural-Forms: nplurals=2; plural=(n != 1);\n"
EOF
}

count=0
for mo in /usr/share/locale/*/LC_MESSAGES/spectacle.mo; do
    [ -e "$mo" ] || continue
    lang="$(printf '%s\n' "$mo" | sed 's#.*/locale/##;s#/LC_MESSAGES.*##')"
    tmp="$(mktemp)"
    if msgunfmt "$mo" -o "$tmp" 2>/dev/null && [ -s "$tmp" ] && grep -q '^msgid "' "$tmp"; then
        mv "$tmp" "$out/$lang.po"
    else
        rm -f "$tmp"
        header "$lang" > "$out/$lang.po"
    fi
    count=$((count + 1))
done

if [ ! -f "$out/en.po" ]; then
    header en > "$out/en.po"
    count=$((count + 1))
fi

echo "exported_locales=$(find "$out" -maxdepth 1 -name '*.po' | wc -l) dir=$out"
