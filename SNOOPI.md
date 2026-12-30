# Snoopi: sealed web editor

Branch `claude/snoopi-isolation`: a thin layer over upstream. The Cargo feature `snoopi`
(off by default, the normal app is unchanged) removes community and external links, downloads,
browser storage, local font access and the page command API, keeps settings in memory, starts in
German, blocks `window.open`, and runs only inside a same-origin host (`?host=parent`).

Not available in this build: Language packs, font download links, "Load System Installed Fonts",
Normal template and preferences across visits. German spelling needs a Language pack upstream,
so there is none. The words `discord*` are not in the English dictionaries (the bundle check
forbids the string).

## Host messages

As upstream (`wordcraft:ready/open/save/dirty/failed`), plus `{type: "wordcraft:request-save"}`
from the same-origin parent: the editor saves and answers with the usual `wordcraft:save`, then
`wordcraft:dirty` `false`, also when nothing had changed. F6 / Shift+F6 release the keyboard focus
and post `{type: "wordcraft:focus-out", backwards: false|true}`.

The page region is fixed to `de-DE` (A4, cm). Carlito and Liberation Sans/Serif are built in for
Calibri, Arial and Times New Roman; other fonts not built in (e.g. Aptos) are shown in a substitute.

## Update from upstream

```sh
git fetch upstream && git merge upstream/main        # on claude/snoopi-isolation
export CRAFT_I18N_DIR=/abs/path/craft-i18n           # the commit in craft-i18n.rev
export CRAFT_FONTS_DIR=/abs/path/craft-fonts         # tested: c1db6d1
# trunk 0.21.14, wasm-bindgen 0.2.129 and wasm-opt on PATH
packaging/snoopi/build.sh /abs/out/wordcraft
packaging/snoopi/sbom.py wordcraft-web > /abs/out/wordcraft.cdx.json
node <snoopi>/scripts/ci/check-editor-bundle-isolation.mjs /abs/out/wordcraft \
  $(sed 's/#.*//' packaging/snoopi/allow-hosts.txt | grep . | sed 's/^/--allow-host=/')
cargo test -p wordcraft-engine --test it contract_fields   # bookmarks, form fields, content controls
```

`allow-hosts.txt` lists text in the binary that looks like a host and is none, or is a link inside
a third-party message or licence. Every new line needs a review.

## Serving

Content-Security-Policy (tested):

```
default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data: blob:; worker-src 'self' blob:; connect-src 'self'; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'
```

Serve `.wasm` as `application/wasm`, with gzip or Brotli. Embed with
`sandbox="allow-scripts allow-same-origin allow-downloads"` (no `allow-popups`).
