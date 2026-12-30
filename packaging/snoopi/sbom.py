#!/usr/bin/env python3
"""CycloneDX 1.5 SBOM of the crates linked into the web build (normal dependencies, wasm32).

Usage: sbom.py <app>-web > <out>.cdx.json   (run in the repository root)
"""
import json
import subprocess
import sys

root_name = sys.argv[1]
meta = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version=1", "--locked", "--filter-platform=wasm32-unknown-unknown",
    f"--manifest-path=apps/{root_name}/Cargo.toml", "--features", "snoopi",
    *(["--no-default-features"] if root_name == "pdfcraft-web" else []),
]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = next(i for i, p in packages.items() if p["name"] == root_name)

seen, todo, graph = {root}, [root], {}
while todo:
    i = todo.pop()
    deps = [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    graph[i] = deps
    for d in deps:
        if d not in seen:
            seen.add(d)
            todo.append(d)


def component(i):
    p = packages[i]
    c = {"type": "library", "bom-ref": i, "name": p["name"], "version": p["version"]}
    if p.get("license"):
        c["licenses"] = [{"expression": p["license"].replace("/", " OR ")}]
    source = p.get("source") or ""
    if source.startswith("registry+"):
        c["purl"] = f"pkg:cargo/{p['name']}@{p['version']}"
    elif source.startswith("git+"):
        c["purl"] = f"pkg:cargo/{p['name']}@{p['version']}?vcs_url={source}"
    return c


print(json.dumps({
    "bomFormat": "CycloneDX",
    "specVersion": "1.5",
    "version": 1,
    "metadata": {"component": component(root) | {"type": "application"}},
    "components": [component(i) for i in sorted(seen - {root})],
    "dependencies": [{"ref": i, "dependsOn": sorted(graph[i])} for i in sorted(graph)],
}, indent=1))
