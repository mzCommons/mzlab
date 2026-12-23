#!/usr/bin/env bash
# The .wasm modules that travel inside the desktop package: the page of the app loads them itself (the plan compiler of the Flow button and the table engine of its result),
# and the app must work on a computer with no internet, so they cannot be fetched from the published site. Which ones is the field `app` of tools/moduli/<name>.toml
# (`python3 tools/moduli.py --list-app`); crates/mzlab-desktop/prepare.py --require-modules stops a package that has none of them.
# tools/build_app_wasm.sh <site/static>   (the manifest holds these modules alone: the page asks it for the others and finds no entry, as on a site built without them)
set -eu
static=${1:-site/static}
out=$static/wasm-feat
. tools/wasm_paralleli.sh
names=$(python3 tools/moduli.py --list-app)
[ -n "$names" ] || { echo "no module has app = true in tools/moduli" >&2; exit 1; }
i=0
pids=""
logs=$(mktemp -d)
for n in $names; do      # one lane per module: their cargo variants differ, so nothing is shared by building them one after another
  ( set -e; wasm_reset; wasm_lane "$PWD/target/lane/app-$i" "$static" "$n"; wasm_wait ) > "$logs/$i" 2>&1 </dev/null &
  pids="$pids $!:$i"
  i=$((i + 1))
done
bad=0
for p in $pids; do
  rc=0; wait "${p%%:*}" || rc=$?
  echo "::group::app wasm lane ${p##*:}"; cat "$logs/${p##*:}"; echo "::endgroup::"
  if [ "$rc" != 0 ]; then bad=1; echo "::error::app wasm lane ${p##*:} exited $rc"; fi
done
rm -rf "$logs"
[ "$bad" = 0 ]
# the table of classes beside the fused attributio module, as in tools/build_feat_wasm.sh (the manifest names it)
if printf '%s\n' "$names" | grep -qx attributio-all; then cp crates/mzlab-feat/data/classi-1.json "$out/attributio-all/classi-1.json"; fi
python3 tools/moduli.py --manifest "$out" --only "$(echo "$names" | tr '\n' ',' | sed 's/,$//')"
