#!/usr/bin/env bash
# The .wasm modules of the readers, one per family of formats (and `valida`, the mzML validator: no reader, its own module) (crates/mzlab-lettori-wasm; each loaded only when a file of its family arrives, never committed), each under its cap (tools/moduli/lettori-*.toml) after
# wasm-opt, and site/static/wasm-lettori/manifest.json with {family: {sha256, byte}} (the worker checks it): tools/build_lettori_wasm.sh <site/static>
# Called by tools/build_feat_wasm.sh, which pages.yml, release.yml and sito-rust.yml already run.
set -eu
out=${1:-site/static}/wasm-lettori
mkdir -p "$out"
. tools/wasm_paralleli.sh   # the families are built in lanes side by side (tools/wasm_lanes.py)
wasm_lanes lettori "${1:-site/static}"
python3 - "$out" <<'P'
import hashlib, json, os, sys
o = sys.argv[1]
m = {}
for fam in sorted(os.listdir(o)):
    w = f"{o}/{fam}/mzlab_lettori_wasm_bg.wasm"
    if os.path.isfile(w):
        b = open(w, "rb").read()
        m[fam] = {"sha256": hashlib.sha256(b).hexdigest(), "byte": len(b)}
json.dump(m, open(f"{o}/manifest.json", "w"), indent=1)
P
