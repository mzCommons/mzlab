# Default library download

The rule that chooses which library packages to download for the open files (see `libraries.md` for the packages themselves). The site and app button that uses it is not part of this rule.

- `crates/mzlab-lib/src/pick.rs`, schema `lib-default/1` (`docs/schemi/lib-default-1.json`): `pick(Counts, packages)` chooses by the MS2 scans (level 2 and up, also without a precursor: MSe, All Ions) of the open files.
- Only positive scans: the ESI+ packages. Only negative: ESI-. Both, or no file, or no MS2: both. Only GC-EI files (ChemStation `DATA.MS`, checked by its type bytes): the EI packages (`"tech": "gc_ei"` in `sources` of the catalogue), polarity `none`; a GC file next to an LC file does not change the LC choice. Packages of both polarities (standards) go with any pick.
- One function for the three halves: the site calls `lib_pick` of the libraries `.wasm` (worker command `pick`), the app the `libpick` op, the CLI `mzlab-cli lib default` (answer only, nothing is downloaded or written with `--dry-run`; exit 3 when a file was read only in part). Each package carries its `description` (the one line of the catalogue, empty when it has none). `energies` and `replicates` of the catalogue are repeated when it has them (`library-install.md`). A package with a polarity other than -1, 0 or 1 is not in the catalogue.
- Tests: `crates/mzlab-lib/src/pick_tests.rs` and `crates/mzlab-cli/src/lib_default_cmd_tests.rs`.
