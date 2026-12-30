#!/bin/sh
# The sealed Snoopi web build (SNOOPI.md). Usage: packaging/snoopi/build.sh <empty output dir>
# Needs CRAFT_I18N_DIR (absolute, a craft-i18n checkout), trunk and wasm-opt on PATH.
set -eu
out=$(mkdir -p "$1" && cd "$1" && pwd)
root=$(cd "$(dirname "$0")/../.." && pwd)
: "${CRAFT_I18N_DIR:?set CRAFT_I18N_DIR to a craft-i18n checkout}"
: "${CRAFT_FONTS_DIR:?set CRAFT_FONTS_DIR to a craft-fonts checkout (Carlito, Liberation)}"
export CRAFT_FONTS_REQUIRED=1

# A filtered copy of craft-i18n: German only (English is the source text), no lines naming the
# community or a web address, and no dictionary word the bundle check forbids.
i18n="$root/target/snoopi-i18n"
rm -rf "$i18n"
mkdir -p "$i18n/locales"
cp -r "$CRAFT_I18N_DIR/locales/de" "$i18n/locales/"
cp -r "$CRAFT_I18N_DIR/language-data" "$i18n/"
sed -i -E '/[Dd]iscord|https?:\/\//d' "$i18n"/locales/de/*.tsv
find "$i18n/language-data" -name '*.dic' -exec sed -i '/^[Dd]iscord/d' {} +

# Small rather than fast: the upstream release profile gives a bundle of over 100 MB.
# LTO stays thin: fat LTO ran out of memory on a 16 GB machine.
cd "$root/apps/wordcraft-web"
CRAFT_I18N_DIR="$i18n" CRAFT_I18N_REQUIRED=1 \
CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=thin \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=symbols \
    trunk build --release --features snoopi --no-sri true --dist "$out"

# The host page's CSP allows no inline script, so trunk's loader moves into a file of its own.
boot=boot-$(sed -n '/<script type="module">/,/<\/script>/p' "$out/index.html" | sed '1d;$d' | sha256sum | cut -c1-16).js
sed -n '/<script type="module">/,/<\/script>/p' "$out/index.html" | sed '1d;$d' > "$out/$boot"
test -s "$out/$boot"
sed -i "/<script type=\"module\">/,/<\/script>/c\\<script type=\"module\" src=\"./$boot\"></script>" "$out/index.html"

# eframe always makes a localStorage-backed store for the app, which this app never reads or
# writes, and there is no switch to leave it out. Cut the one line that reaches browser storage
# (the import is renamed to say so; same length, so the wasm stays valid).
sed -i -E 's/(getObject\(arg0\)|arg0)\.localStorage;/null;/; s/__wbg_localStorage_/__wbg_sealed_store_/g' "$out"/*-web-*.js
LC_ALL=C sed -i 's/__wbg_localStorage_/__wbg_sealed_store_/g' "$out"/*-web-*_bg.wasm
! grep -q localStorage "$out"/*-web-*.js
