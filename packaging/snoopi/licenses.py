#!/usr/bin/env python3
"""Licence texts of the crates linked into the web build (normal dependencies, wasm32), for the release archive.

Usage: licenses.py <app>-web > THIRD-PARTY-LICENSES.txt   (run in the repository root, after sbom.py's set-up)
"""
import json
import pathlib
import re
import subprocess
import sys

root_name = sys.argv[1]
wanted = {(c["name"], c["version"]) for c in json.loads(subprocess.check_output(
    [sys.executable, str(pathlib.Path(__file__).with_name("sbom.py")), root_name]))["components"]}
meta = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version=1", "--locked", f"--manifest-path=apps/{root_name}/Cargo.toml",
    "--features", "snoopi", *(["--no-default-features"] if root_name == "pdfcraft-web" else []),
]))
texts, missing = {}, []
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if (p["name"], p["version"]) not in wanted:
        continue
    folder = pathlib.Path(p["manifest_path"]).parent
    label = f"{p['name']} {p['version']} ({p.get('license') or 'see text'})"
    found = []
    # A workspace member's licence often stands only in the repository root.
    for base in [folder, *([] if (p.get("source") or "").startswith("registry+") else [folder.parent, folder.parent.parent])]:
        found = [f for f in sorted(base.iterdir()) if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name)]
        if found:
            break
    for f in found:
        texts.setdefault(f.read_text(errors="replace").strip(), []).append(label)
    if not found:
        missing.append(f"{label}, authors: {', '.join(p.get('authors') or []) or 'not stated'}, {p.get('repository') or ''}")
for text, labels in texts.items():
    print("=" * 100, *sorted(set(labels)), "-" * 100, text, "", sep="\n")
print("=" * 100, "Published without a licence file (licence as stated in the package):", *missing, sep="\n")
