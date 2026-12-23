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
# or of mzlab-feat-wasm is told apart by its features: agilent, sciex and thermo of the readers, untargeted, flow_formula and flow_stat of the finder.
case " $* " in
  *" -p mzlab-wasm "*|*" -p mzlab-filemethod-wasm "*|*" -p mzlab-specdeconv-wasm "*|*" -p mzlab-methodview-wasm "*|*" -p mzlab-msngrafo-wasm "*|*" -p mzlab-ion-wasm "*|*" -p mzlab-calc-wasm "*|*" -p mzlab-search-wasm "*|*" -p mzlab-reflist-wasm "*|*" -p mzlab-rotte-wasm "*|*" -p mzlab-mobility-wasm "*|*" -p mzlab-dad-wasm "*|*" -p mzlab-rawxic-wasm "*|*" -p mzlab-ms2annot-wasm "*|*" -p mzlab-samplepair-wasm "*|*" -p mzlab-pack-wasm "*|*" -p mzlab-rawms2-wasm "*|*" -p mzlab-sequence-wasm "*|*" -p mzlab-agilentm-wasm "*|*" -p mzlab-estimate-wasm "*|*" -p mzlab-functions-wasm "*|*" -p mzlab-rawprofile-wasm "*|*" -p mzlab-rawcomp-wasm "*|*" -p mzlab-isofit-wasm "*|*" -p mzlab-rawiso-wasm "*|*" -p mzlab-rolewords-wasm "*|*" -p mzlab-specpeak-wasm "*|*" -p mzlab-rawscan-wasm "*|*" -p mzlab-ionfacts-wasm "*|*" -p mzlab-textread-wasm "*|*" -p mzlab-msnregole-wasm "*|*" -p mzlab-manions-wasm "*|*" -p mzlab-ticfondo-wasm "*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  *" -p mzlab-lettori-wasm "*"--features agilent"*|*" -p mzlab-lettori-wasm "*"--features sciex"*|*" -p mzlab-lettori-wasm "*"--features thermo"*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
  *" -p mzlab-feat-wasm "*"--features untargeted"*|*" -p mzlab-feat-wasm "*"--features flow_formula"*|*" -p mzlab-feat-wasm "*"--features flow_stat"*) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2 ;;
esac
# `chem` builds mzlab-core at "z": it reads no file, only formulas and small JSON, and its time is all in the GFN2-xTB matrices (sci-form, mzlab-chem). 7 KB less (DRAW-REACTIVITY-TAB).
# `textread` and `calc` too: each request is a short text or a list of texts, not a file. 15-17 % smaller, same results; the slowest case measured, a filter
# over 20,000 rows, takes 29-34 ms instead of 17-24 (WASM-NEAR-CAP, docs/agenti/wasm-potential.md section 14).
# `flowplan` and `flowtp` (one package): names and small JSON in, one call per plan; 23-24 % smaller, 1,000 files in 57 ms instead of 42 (section 15).
# `lettori-shimadzu` and `lettori-sciexmetodo` too: 12 and 16 % smaller, 6 % slower on real files (section 16).
case " $* " in *" -p mzlab-chem-wasm "*|*" -p mzlab-textread-wasm "*|*" -p mzlab-calc-wasm "*|*" -p mzlab-flowplan-wasm "*|*" -p mzlab-lettori-wasm "*"--features shimadzu"*|*" -p mzlab-lettori-wasm "*"--features sciexmetodo"*) set -- --config 'profile.release.package.mzlab-core.opt-level="z"' "$@" ;; esac
# "s", 3 to 8 % smaller, for the modules that were over their cap (sections 17 and 19): two of Thermo, five more readers, four of mzlab-feat-wasm, and three small
# ones. "z" saves more but the method of a Thermo file and the formulas take 40 % longer. Not `lettori-sciex`: its scans take 87 % longer. The space after a
# feature keeps `sciex-cold` apart from `sciex`, `bruker` from `brukerbaf`.
case " $* " in *" -p mzlab-lettori-wasm "*"--features thermo"*|*" -p mzlab-lettori-wasm "*"--features waters "*|*" -p mzlab-lettori-wasm "*"--features bruker "*|*" -p mzlab-lettori-wasm "*"--features hdf5 "*|*" -p mzlab-lettori-wasm "*"--features mzpeak "*|*" -p mzlab-lettori-wasm "*"--features sciex-cold "*|*" -p mzlab-feat-wasm "*"--features flow_stat "*|*" -p mzlab-feat-wasm "*"--features flow_tab "*|*" -p mzlab-feat-wasm "*"--features flow_formula "*|*" -p mzlab-feat-wasm "*"--features detect,proofs,"*|*" -p mzlab-mobility-wasm "*|*" -p mzlab-manions-wasm "*|*" -p mzlab-rolewords-wasm "*) set -- --config 'profile.release.package.mzlab-core.opt-level="s"' "$@" ;; esac
RUSTC_BOOTSTRAP=1 exec cargo --config 'target.wasm32-unknown-unknown.rustflags=["-Zlocation-detail=none"]' "$@"
