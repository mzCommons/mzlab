# Find in installed libraries

One lookup of a name, formula, InChIKey or precursor m/z in the metadata of several libraries at once (see `libraries.md` for the libraries themselves). Peaks are never read.

- `crates/mzlab-lib/src/find.rs`, schema `lib-find/1` (`docs/schemi/lib-find-1.json`): `Catalog` (the entries of one library without peaks, from a text file, a `.mzlib` in memory or an `.mzlib` read through a `Source`) and `find_catalogs`.
- `by` is `auto` (a number is an m/z, 14 capitals or a full InChIKey an InChIKey, capitals with digits a formula, else a name), `name` (contains, or the whole name with `exact`), `formula`, `inchikey` (14 letters match the skeleton) or `mz` (`ppm`, default 10).
- `duplicates` lists a compound (InChIKey skeleton, adduct, polarity) that is among the hits of more than one library. It is a warning, never a merge.
- One function for the three halves: the site calls `Finder` of the libraries `.wasm` (worker command `find`, `libreria-find.js`, form in `libreria-trova.js`), the app the `libfind` op, the CLI `mzlab-cli lib find VALUE LIBRARY...`.
- Tests: `crates/mzlab-lib/src/find_tests.rs`, `crates/mzlab-cli/src/lib_find_cmd_tests.rs`, `crates/mzlab-desktop/tests/parity_libfind.rs` (app and `.wasm` leg, `tests/test_libfind_wasm.py`), `tests_e2e/e2e_library_find.py`.
- Not done yet (issue #5615): the link of personal lists to blanks (the issue asks what is linked to what).

## Portable list of the installed libraries (`lib-manifest/1`)

- `crates/mzlab-lib/src/manifest.rs`, schema `lib-manifest/1` (`docs/schemi/lib-manifest-1.json`): per library `name`, `kind`, `tech`, `source`, `version`, `sha256` of the source, `fingerprint` of the content (the SHA-256 of a text file, the content id of an `.mzlib`), `spectra`, `licenses`. A text library has no source or version.
- With an `against` list (made on another machine) the document also has `diff`: `same` (equal fingerprint), `changed` (same source, another version), `only_here`, `only_there`. Nothing is downloaded or changed.
- One function for the three halves: `Finder.manifest` of the libraries `.wasm` (worker command `find` with `op: "manifest"`; buttons in the same section of the Library window), the `libmanifest` op of the app, `mzlab-cli lib manifest FILE... [--against LIST.json]`.
- Tests: `manifest_tests.rs`, `lib_manifest_cmd_tests.rs`, `parity_libfind.rs`, `tests_e2e/e2e_library_find.py`.

## Installed libraries in a Flow plan (`installed:ID`)

- One choice for the three halves (`crates/mzlab-lib/src/flowmatch/installed.rs`, `choose`): the libraries of an ion mode, GC-EI left out, in the order of their file names, up to the limit of one match; `left_out` names the rest. The site calls it for "Installed libraries (ESI+ / ESI−)" (`libreria-flow.js`), the CLI for `lib manifest --pol`.
- The plan names each `.mzlib` with the SHA-256 of the **file** (never the `sha256` of its source, which `lib-manifest/1` also has). `S.samplesJson` keeps `installed:ID`, never the bytes. Polarity and technique come from the package itself (`Lib.info()`), not from the folder inventory.
- Two libraries with one name both stay (`x (2).mzlib`); a file of the user keeps its name, and a set replaced in one step stays in the others.
- When a step reads the library, other bytes are `err.flow.library.changed` and a removed file is `err.flow.library.missing`, in the site (`libOf` of `flow-web-ident.js`) and in the app (`crates/mzlab-desktop/src/flow_installed.rs`, before run, reuse and live run). On the site a result already made from the named bytes is reused without a new read.
- Tests: `flowmatch/installed_tests.rs`, `crates/mzlab-desktop/tests/flow_installed.rs`, `tests_e2e/e2e_flow_installed_libs.py`.
