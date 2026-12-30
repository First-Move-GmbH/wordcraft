#!/bin/sh
# The sealed Snoopi web build (SNOOPI.md). Usage: packaging/snoopi/build.sh <empty output dir>
# Needs CRAFT_I18N_DIR (absolute, a craft-i18n checkout), trunk and wasm-opt on PATH.
set -eu
out=$(mkdir -p "$1" && cd "$1" && pwd)
root=$(cd "$(dirname "$0")/../.." && pwd)
: "${CRAFT_I18N_DIR:?set CRAFT_I18N_DIR to a craft-i18n checkout}"

# A filtered copy of craft-i18n: German only (English is the source text), no lines naming the
# community or a web address, and no dictionary word the bundle check forbids.
i18n="$root/target/snoopi-i18n"
rm -rf "$i18n"
mkdir -p "$i18n/locales"
cp -r "$CRAFT_I18N_DIR/locales/de" "$i18n/locales/"
cp -r "$CRAFT_I18N_DIR/language-data" "$i18n/"
rm -rf "$i18n/language-data/en-au" "$i18n/language-data/en-ca" "$i18n/language-data/it"
sed -i -E '/[Dd]iscord|https?:\/\//d' "$i18n"/locales/de/*.tsv
find "$i18n/language-data" -name '*.dic' -exec sed -i '/^[Dd]iscord/d' {} +

# Small rather than fast: the upstream release profile gives a bundle of over 100 MB.
cd "$root/apps/wordcraft-web"
CRAFT_I18N_DIR="$i18n" CRAFT_I18N_REQUIRED=1 \
CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=fat \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=symbols \
    trunk build --release --features snoopi --dist "$out"

# The host page's CSP allows no inline script, so trunk's loader moves into a file of its own.
boot=boot-$(sed -n '/<script type="module">/,/<\/script>/p' "$out/index.html" | sed '1d;$d' | sha256sum | cut -c1-16).js
sed -n '/<script type="module">/,/<\/script>/p' "$out/index.html" | sed '1d;$d' > "$out/$boot"
test -s "$out/$boot"
sed -i "/<script type=\"module\">/,/<\/script>/c\\<script type=\"module\" src=\"./$boot\"></script>" "$out/index.html"
