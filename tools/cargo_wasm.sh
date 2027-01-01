#!/usr/bin/env bash
# `cargo` for the .wasm of the SITE: tools/cargo_wasm.sh build --locked --release --target wasm32-unknown-unknown -p <crate> ...
# Adds `-Zlocation-detail=none` (no file:line in the panic payload of the .wasm, ~40-80 KB per module; the message stays for the crash hook) on the pinned stable rustc through RUSTC_BOOTSTRAP.
# The variable lives only here: .cargo/config.toml and every native build (CLI, desktop, tests) never see it (tests/test_guardie_regole.py).
set -eu
# MZLAB_WASM_CDYLIB=1 (every site module): `build` becomes `rustc --crate-type cdylib`, the cdylib alone. With the rlib beside it (the tests link it) cargo
# drops `lto = true`; a module is 6-11 % smaller with it, at the same speed and with the same bytes out (docs/agenti/wasm-potential.md §10).
if [ "${MZLAB_WASM_CDYLIB:-}" = 1 ] && [ "${1:-}" = build ]; then shift; set -- rustc "$@" --crate-type cdylib; fi
# Two codegen units for the ENGINE .wasm only (`-p mzlab-wasm`; the shared `release` profile keeps one unit for the native builds): the engine is 2.9 % smaller (gzip 1.2 %)
# with the same index/table bytes and speed within noise (docs/agenti/wasm-potential.md §11, WASM-CGU-2-ADOPT). The libraries module grew 1.3 % with two units
# (677,599 -> 686,538 B, CI), so the other modules stay at one unit until each is measured. The caps follow the CI size lines.
# The same for the modules that shrink by more than 1 % (bytes and gzip) with two units, measured one by one with tools/banco_cgu.py (docs/agenti/wasm-potential.md section 12,
# WASM-CGU-2-PER-MODULE). The others (hr, table, finder-lr, attributio-all, librerie, chem, most readers, ...) grow or gain too little and stay at one unit. A module of the readers
# is told apart by its feature: agilent, sciex and thermo.
case " $* " in
  *" -p mzlab-wasm "*|*" -p mzlab-filemethod-wasm "*|*" -p mzlab-rotte-wasm "*|*" -p mzlab-raw-wasm "*|*" -p mzlab-spectrum-wasm "*|*" -p mzlab-pack-wasm "*|*" -p mzlab-feat-table-wasm "*|*" -p mzlab-figure-wasm "*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  *" -p mzlab-msngrafo-wasm "*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  # four units: 2 % less than two on two commits, 1,000 names and the box within 2 % (#9767)
  *" -p mzlab-search-wasm "*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4 ;;
  *" -p mzlab-lettori-wasm "*"--features agilent"*|*" -p mzlab-lettori-wasm "*"--features sciex"*|*" -p mzlab-lettori-wasm "*"--features thermo"*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
esac
# `raw` and `lettori-aperti` build mzlab-core at "s" (WASM-JOIN-RAW, WASM-JOIN-OPEN): 7 and 4 % smaller, the same time on real files (docs/agenti/wasm-join.md). `lettori-valida` too (MZML-REWRITE): 2 %
# smaller, the same time on a 45 MB mzML; at "z" the validator takes 34 % longer.
case " $* " in *" -p mzlab-raw-wasm "*|*" -p mzlab-lettori-wasm "*"--features aperti"*|*" -p mzlab-lettori-wasm "*"--features valida"*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
# `chem` builds mzlab-core at "z": it reads no file, only formulas and small JSON, and its time is all in the GFN2-xTB matrices (sci-form, mzlab-chem). 7 KB less (DRAW-REACTIVITY-TAB).
# `search` stays at 3: at "z" it is 49 kB less after gzip, but a list of 3,000 ions or 1,000 sample names takes twice as long (docs/agenti/wasm-join.md).
# `flowplan`: names and small JSON in, one call per plan; 23-24 % smaller, 1,000 files in 57 ms instead of 42 (section 15).
# `publink`: a link and a file list of a few kB in; only the MD5 of a download is long, and the network is slower.
# `lettori-shimadzu` and `lettori-sciexmetodo` too: 12 and 16 % smaller, 6 % slower on real files (section 16).
# `lettori-waters`: 6 % smaller than at "s", 0.99-1.06 times the time on real files (wasm-caps-log.d/AG-WASM-SIZE-START.md). The space after the feature ends its name.
case " $* " in *" -p mzlab-chem-wasm "*|*" -p mzlab-flowplan-wasm "*|*" -p mzlab-publink-wasm "*|*" -p mzlab-lettori-wasm "*"--features shimadzu"*|*" -p mzlab-lettori-wasm "*"--features sciexmetodo"*|*" -p mzlab-lettori-wasm "*"--features waters "*) set -- --config 'profile.release.package.mzlab-core.opt-level="z"' "$@" ;; esac
# "s" for modules that were over their cap: Thermo (section 17), `lettori-agilent` (20) and `hr` (21); 3 to 8 % smaller. "z" saves more but the
# method of a Thermo file and the formulas take 40 % longer. Not `lettori-sciex`: its scans take 87 % longer. The space after a feature ends its name.
case " $* " in *" -p mzlab-lettori-wasm "*"--features thermo"*|*" -p mzlab-lettori-wasm "*"--features agilent"*|*" -p mzlab-feat-wasm "*"--features detect,proofs,"*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
# `rotte`, `msngrafo` and `flowcal` at "s": 11, 5 and 5 % smaller, the same time on their heavy calls
# (wasm-caps-log.d/AG-WASM-SIZE-START.md). "z" takes `rotte` 25 % down, but its compound and union routes take up to 1.7 times as long.
case " $* " in *" -p mzlab-rotte-wasm "*|*" -p mzlab-msngrafo-wasm "*|*" -p mzlab-flowcal-wasm "*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
# `molkit`: its time is in `mzlab-mol`, so "s" for mzlab-core costs nothing (#9767).
case " $* " in *" -p mzlab-mol-wasm "*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
# `lettori-agilent` reads only small metadata texts with quick-xml: "s" makes it smaller than "z" (wasm-caps-log.md).
case " $* " in *" -p mzlab-lettori-wasm "*"--features agilent"*) set -- --config 'profile.release.package.quick-xml.opt-level="s"' "$@" ;; esac
# `librerie`: std is built here, with its small sort (WASM-CAPS-REMAINING, #9767). -6 % (its std sorts, about 30 KB, are all stable ones, so the bytes out are the
# same); import, identity and analogs take the same time (tools/bench_lazy.py). NOT for the others: `hr` detect and align take 10 % longer, `tp_link_interp` of
# `interp` too, and the sorts with equal keys of `hr` and the engine could leave another order than the native build. It needs the `rust-src` of rust-toolchain.toml.
case " $* " in *" -p mzlab-lib-wasm "*) set -- -Zbuild-std=std,panic_abort -Zbuild-std-features=optimize_for_size "$@" ;; esac
# `raw`: quick-xml at "s" takes 10 kB off, with the same bytes and the same time (within 4 %) on a 1.4 GB mzML (wasm-caps-log.d/WASM-RAW-XML.md).
case " $* " in *" -p mzlab-raw-wasm "*) set -- --config 'profile.release.package.quick-xml.opt-level="s"' "$@" ;; esac
RUSTC_BOOTSTRAP=1 exec cargo --config 'target.wasm32-unknown-unknown.rustflags=["-Zlocation-detail=none"]' "$@"
