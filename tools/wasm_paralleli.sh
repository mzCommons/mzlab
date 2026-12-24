# Sourced by tools/build_feat_wasm.sh and tools/build_lettori_wasm.sh: runs the wasm-bindgen + wasm-opt of a module in the background while cargo builds the next one
# (the final link of a crate is single-threaded and so is wasm-opt, so they overlap on the 4 CPUs of a runner). Output stays in order: each job logs to a file, wasm_wait prints them.
# wasm_pack <dir> <crate wasm file> <limit> <label> [wasm-opt flags]: copies the .wasm cargo just wrote (the next build overwrites it) and packs it into <dir>.
wasm_reset() { wasm_jobs=$(mktemp -d); wasm_pids=""; wasm_n=0; }
wasm_reset
wasm_pack() {
  local dir=$1 src=$2 limit=$3 label=$4; shift 4
  wasm_n=$((wasm_n + 1))
  local own="$wasm_jobs/$wasm_n"
  mkdir -p "$own"
  cp "$src" "$own/"
  local file=$(basename "$src")
  (
    wasm-bindgen --target web --no-typescript --out-dir "$dir" "$own/$file" </dev/null &&
      tools/wasm_opt.sh "$dir/${file%.wasm}_bg.wasm" "$limit" "$label" "$@" </dev/null
  ) > "$own.log" 2>&1 &
  wasm_pids="$wasm_pids $!:$wasm_n"
}
# waits for every job, prints their logs in the order they started, fails if one failed
wasm_wait() {
  local bad=0 p rc
  for p in $wasm_pids; do
    rc=0; wait "${p%%:*}" || rc=$?
    cat "$wasm_jobs/${p##*:}.log"
    if [ "$rc" != 0 ]; then bad=1; echo "::error::wasm job ${p##*:} (pid ${p%%:*}) exited $rc"; fi      # never a silent failure
  done
  wasm_pids=""
  rm -rf "$wasm_jobs"
  [ "$bad" = 0 ]
}
# wasm_lanes <part> <static>: builds the modules of a part (tools/moduli/*.toml) in the lanes of tools/wasm_lanes.py, side by side. A lane has a cargo target directory of its own
# (target/lane/<part>-<n>: cargo locks the directory, so two builds never share one), builds its modules one after another and prints one log when it ends.
# At most MZLAB_WASM_LANES lanes at once (default: the CPUs). Fails if one lane failed, after all have ended.
wasm_lanes() {
  local part=$1 static=$2 logs lane i=0 p rc bad=0 pids="" max=${MZLAB_WASM_LANES:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)}
  # its own assignment: a failure of the script stops the build here, it never means "no modules"
  local plan; plan=$(python3 tools/wasm_lanes.py "$part") || return 1
  [ -n "$plan" ] || { echo "no modules in part $part" >&2; return 1; }
  logs=$(mktemp -d)
  while read -r lane; do
    while [ "$(jobs -pr | wc -l)" -ge "$max" ]; do sleep 0.2; done
    ( set -e; wasm_reset; wasm_lane "$PWD/target/lane/$part-$i" "$static" $lane; wasm_wait ) > "$logs/$i" 2>&1 </dev/null &
    pids="$pids $!:$i"
    i=$((i + 1))
  done <<<"$plan"
  for p in $pids; do
    rc=0; wait "${p%%:*}" || rc=$?
    echo "::group::lane ${p##*:} of part $part"; cat "$logs/${p##*:}"; echo "::endgroup::"
    if [ "$rc" != 0 ]; then bad=1; echo "::error::lane ${p##*:} of part $part exited $rc"; fi
  done
  rm -rf "$logs"
  [ "$bad" = 0 ]
}
# the builds of one lane, one cargo call per module (a single call would unify the features of mzlab-core and change the bytes); wasm_pack copies the file at once, the next build may overwrite it
wasm_lane() {
  local dir=$1 static=$2 n riga uscita pacchetto flags tetto opt t0; shift 2
  for n in "$@"; do
    riga=$(python3 tools/moduli.py --row "$n")
    IFS='|' read -r uscita pacchetto flags tetto opt <<<"$riga"
    t0=$SECONDS
    # shellcheck disable=SC2086
    # every module is built as the cdylib alone, so LTO runs (with the rlib beside it cargo drops it: chem -49 kB, search -22 kB, calc -24 kB; tools/cargo_wasm.sh)
    CARGO_TARGET_DIR=$dir MZLAB_WASM_CDYLIB=1 tools/cargo_wasm.sh build --locked --release --target wasm32-unknown-unknown -p "$pacchetto" $flags
    echo "$n: built in $((SECONDS - t0)) s"
    wasm_pack "$static/$uscita" "$dir/wasm32-unknown-unknown/release/${pacchetto//-/_}.wasm" "$tetto" "$n" "$opt"
  done
}
