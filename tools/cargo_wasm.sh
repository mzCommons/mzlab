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
# or of mzlab-feat-wasm is told apart by its features: agilent, sciex and thermo of the readers, untargeted and flow_formula of the finder.
case " $* " in
  *" -p mzlab-wasm "*|*" -p mzlab-filemethod-wasm "*|*" -p mzlab-specdeconv-wasm "*|*" -p mzlab-search-wasm "*|*" -p mzlab-rotte-wasm "*|*" -p mzlab-mobility-wasm "*|*" -p mzlab-dad-wasm "*|*" -p mzlab-raw-wasm "*|*" -p mzlab-ms2annot-wasm "*|*" -p mzlab-pack-wasm "*|*" -p mzlab-isofit-wasm "*|*" -p mzlab-ticfondo-wasm "*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  *" -p mzlab-msngrafo-wasm "*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  *" -p mzlab-lettori-wasm "*"--features agilent"*|*" -p mzlab-lettori-wasm "*"--features sciex"*|*" -p mzlab-lettori-wasm "*"--features thermo"*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  *" -p mzlab-feat-wasm "*"--features untargeted"*|*" -p mzlab-feat-wasm "*"--features flow_formula"*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
esac
# `raw` and `lettori-aperti` build mzlab-core at "s" (WASM-JOIN-RAW, WASM-JOIN-OPEN): 7 and 4 % smaller, the same time on real files (docs/agenti/wasm-join.md).
case " $* " in *" -p mzlab-raw-wasm "*|*" -p mzlab-lettori-wasm "*"--features aperti"*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
# `chem` builds mzlab-core at "z": it reads no file, only formulas and small JSON, and its time is all in the GFN2-xTB matrices (sci-form, mzlab-chem). 7 KB less (DRAW-REACTIVITY-TAB).
# `search` stays at 3: at "z" it is 49 kB less after gzip, but a list of 3,000 ions or 1,000 sample names takes twice as long (docs/agenti/wasm-join.md).
# `flowplan` and `flowtp` (one package): names and small JSON in, one call per plan; 23-24 % smaller, 1,000 files in 57 ms instead of 42 (section 15).
# `lettori-shimadzu` and `lettori-sciexmetodo` too: 12 and 16 % smaller, 6 % slower on real files (section 16).
case " $* " in *" -p mzlab-chem-wasm "*|*" -p mzlab-flowplan-wasm "*|*" -p mzlab-lettori-wasm "*"--features shimadzu"*|*" -p mzlab-lettori-wasm "*"--features sciexmetodo"*) set -- --config 'profile.release.package.mzlab-core.opt-level="z"' "$@" ;; esac
# "s" for modules that were over their cap: Thermo (section 17), `lettori-agilent` (20), `lettori-waters`, `formula`, `hr` and `mobility` (21); 3 to 8 % smaller. "z" saves more but the
# method of a Thermo file and the formulas take 40 % longer. Not `lettori-sciex`: its scans take 87 % longer. The space after a feature ends its name.
case " $* " in *" -p mzlab-lettori-wasm "*"--features thermo"*|*" -p mzlab-lettori-wasm "*"--features agilent"*|*" -p mzlab-lettori-wasm "*"--features waters "*|*" -p mzlab-feat-wasm "*"--features flow_formula "*|*" -p mzlab-feat-wasm "*"--features detect,proofs,"*|*" -p mzlab-mobility-wasm "*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
# `lettori-agilent` reads only small metadata texts with quick-xml: "s" makes it smaller than "z" (wasm-caps-log.md). `mobility` too: its time is in the arrays of the spectra.
case " $* " in *" -p mzlab-lettori-wasm "*"--features agilent"*|*" -p mzlab-mobility-wasm "*) set -- --config 'profile.release.package.quick-xml.opt-level="s"' "$@" ;; esac
RUSTC_BOOTSTRAP=1 exec cargo --config 'target.wasm32-unknown-unknown.rustflags=["-Zlocation-detail=none"]' "$@"
