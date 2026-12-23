#!/usr/bin/env bash
# Collects the licenses of all libraries that become part of the programs. Run it after a change
# to the dependencies. Needs cargo and python3.
set -euo pipefail
cd "$(dirname "$0")"

cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | python3 -c '
import json, pathlib, sys

data = json.load(sys.stdin)
packages = {package["id"]: package for package in data["packages"]}
nodes = {node["id"]: node for node in data["resolve"]["nodes"]}

# Only what is needed at runtime, not to build or test
used, waiting = set(), [data["resolve"]["root"]]
while waiting:
    current = waiting.pop()
    if current not in used:
        used.add(current)
        waiting += [dep["pkg"] for dep in nodes[current]["deps"] if any(kind["kind"] is None for kind in dep["dep_kinds"])]
# The parts of GW2RPC itself have no source.
used = {id for id in used if packages[id]["source"]}

texts = {}
for package in sorted((packages[id] for id in used), key=lambda package: package["name"]):
    files = sorted(path for path in pathlib.Path(package["manifest_path"]).parent.glob("*") if path.is_file() and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")))
    # Most packages can be used under either MIT or Apache. The shorter MIT is enough then.
    files = [path for path in files if "MIT" in path.name.upper()] or files
    text = "\n\n".join(path.read_text(encoding="utf8", errors="replace").strip() for path in files) or "License: " + str(package["license"])
    texts.setdefault(text, []).append("{name} {version}".format(**package))

print("GW2RPC contains the following libraries.")
for text, names in texts.items():
    print("\n" + "=" * 80 + "\n" + ", ".join(names) + "\n" + "=" * 80 + "\n\n" + text)
' > third-party-licenses.txt
