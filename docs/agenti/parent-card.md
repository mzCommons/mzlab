# The parent card (`parent/1`): one compound as a Flow input

One function, `mzlab_feat::chem::parent_card::parent_json` (`crates/mzlab-feat/src/chem/parent_card.rs`, feature `check`), built only from functions that exist:
- the structure of a spec (`chem::draw::draw`: SMILES, molfile, name or InChIKey of the molecules database; an InChI string alone is read from its main layer, as in `mol draw`);
- formula, masses and logP (`chem::descriptors::descriptors_of`);
- the common adducts per polarity (`adduct_table::table`) and the unit isotope pattern of the first adduct of each polarity (`ionpattern`);
- the ionisable groups (`chem::protomer`, moved from `mzlab-chem` to `mzlab-feat` so the molkit `.wasm` can carry it; `mzlab_chem::protomer` still re-exports it).
Schema `docs/schemi/parent-1.json`.

## Faces (same bytes, `tests/dati/parent_card.json`, made by `tools/parent_card_golden.py`)
| Face | Route | Test |
|---|---|---|
| engine | `parent_json(request)` | `crates/mzlab-feat/tests/parent_card.rs` |
| CLI | `mzlab-cli mol parent SPEC [--set db\|name\|adduct\|rt=V] [--ms2 FILE --scan N [--sample ID]] [--out PATH] [--json]` | `mol_parent_cmd_tests.rs`, `chem_contract_tests.rs` |
| app | `feat/grafo` kind `parent` (`feat_graph.rs`) | `crates/mzlab-desktop/tests/labels.rs` |
| site | molkit `.wasm` `parent(request)`, the card of the Flow input (`flow/lazy/flow-parent-card.js`, opened by `flow-parent.js`) | `tests/test_parent_wasm.py` (wasm = CLI = fixture) |

## Structure file (`.mol`, `.sdf`)
- The Flow card has a file control: the bytes go through `open/1` (molkit `.wasm` `open_file`, app `feat/grafo` kind `open`), then the card of `molfile:` + the text.
- `mol parent FILE` reads a path the same way (`file:` lines on standard error for a charset change).
- An SDF of several records gives the card of the first and the warning `records`.
- A card made from a file keeps `input.spec: "molfile"`: the Flow shows it as kept. An ion, time or MS2 change sends the stored card back (request key `card`, `mol parent --card FILE`): the structure is read from its SMILES, its `input`, name and source notes (`molfile_version`, `records`, any note the builder does not write itself) are kept, the settings are the new ones.
- The pKa groups keep the order and atom numbers of the file when the SMILES gives the same groups; otherwise the card lists those of the SMILES and warns `card`. Fixture `tests/dati/parent_kept.json` (same tool; engine `parent_kept.rs`, desktop `parent_file.rs`, CLI, `test_parent_file_wasm.py`, e2e).
- Fixture `tests/dati/parent_file.json` (same tool); tests `test_parent_file_wasm.py`, desktop `parent_file.rs`, `mol_parent_cmd_tests.rs`, `parent_card.rs`, e2e.


## Reference MS2 check (`parentms2/1`)
- One function, `mzlab_core::parentms2::check` (schema `docs/schemi/parentms2-1.json`): the mzML read once in blocks (any size), its SHA-256 and the spectrum of the card's scan (scan number as `spectrum get --scan`), compared with the card's SHA-256 (`same_file`); the 10 most intense peaks in `top`.
- A scan the file does not hold is `err.parent.scan` (exit 5; `file`, `scan`, `spectra`, `first`, `last`), never a silent card. Warnings `level` (MS1), `empty`, `sha256`.
- Faces: CLI `mol parent-ms2 FILE [--scan N] [--card CARD]` (`mol_parent_ms2_cmd_tests.rs`); site: engine `.wasm` `parent_ms2` through the worker op `parentms2` (`MZLAB_RUST.rpc`, `tests/test_parent_ms2_wasm.py`: `.wasm` = CLI); app `feat/grafo` kind `parentms2` with the file of the disk by number (`fid`, read in blocks with a `BufReader` as the CLI, any size; the older base64 `data` still answers) (`crates/mzlab-desktop/tests/parent_ms2.rs`).
- The Flow card reads the scan before it keeps the link and shows the sticks and the most intense peaks. With the engine off the site falls back to the page hash (up to 256 MB) and says the scan was not read.
  In the app the card's two choosers open the system dialogs (`MZLAB_PICK_FILES`, `MZLAB_PICK_FOLDER` of the shim: commands `pick_files`, `pick_folder` = `State::pick_folder`, a folder's files named from its parent, at most 10,000 files, `err.file.folder`).
  The page never holds the bytes; only an older app without those dialogs still sends the bytes and leaves a file over 256 MB to the CLI.
- `mol parent --ms2` itself still only hashes the file (its bytes are unchanged); a `.D` folder is hashed by its `AcqData/MSScan.bin`.
- **Vendor files** (`parentms2_set.rs`, `check_set`): a Thermo `.raw`, a SCIEX `.wiff` + `.wiff.scan`, an Agilent `.D` give the same document plus `source` (`format`, `sample`, `sample_name`, `samples`, `hashed`, `members`).
  An mzML has no `source`: its bytes are unchanged. The scan number follows `spectrum get --scan` on the sample (`--sample ID`, default the first, a stderr note when there are several; `err.sample.unknown` exit 5).
  The SHA-256 is that of the member the card names (`hashed_member`: the `.wiff`, not the `.wiff.scan`; the `.raw`; the `.D`'s `AcqData/MSScan.bin`).
- Vendor faces: CLI and app open the set with `mzlab_lettori::open_sample` (app: `feat/grafo` kind `parentms2` with `members: [{name, fid}]`, the members memory-mapped from the disk; `[{name, data}]` base64 from an older app).
  The site: engine `.wasm` `parent_ms2_native` (worker op `parentms2` with `members`, `rust-nativo.js` `parentMs2`), a `.raw` through the `thermo` module (`lettore-esterno.js`).
  The Flow card takes several Files (a `.wiff` needs its `.wiff.scan`) or a `.D` folder and shows "Read from" (format, sample, hashed member). Engine off: a vendor file is not kept (no page hash).
- **Sample on the card**: `mol parent --ms2 FILE --scan N --sample ID` writes `ms2.sample` (only when given: other cards keep their bytes; not for an mzML).
  `mol parent-ms2 --card` reads that sample (`--sample` wins; on an mzML it is set aside with a note). The Flow card lists the samples of a picked file
  (`nativeSamples`, the engine's `native_samples`) in "Sample"; a choice reads that sample's scan, then keeps it. Fixture case `ms2_vendor_sample`.
  Tests: `tests/test_parent_ms2_vendor_wasm.py` (`.wasm` = CLI: wiff samples 1 and 2, `.D`, `.raw`), `crates/mzlab-desktop/tests/parent_ms2_vendor.rs` (app), step `ms2_vendor` of `tests_e2e/e2e_flow_parent_card.py`.

Request: `{"spec", "db", "name", "adduct", "rt", "ms2": {"file", "sha256", "scan", "sample"}}`, only `spec` required; or `card` (a stored `parent/1`) in place of `spec` and `db`. The CLI hashes `--ms2 FILE` (SHA-256, file name kept, the file is not read otherwise) and needs `--scan` with it. Errors `err.parent.request|adduct|rt|ms2|formula` (formula: an element outside the adduct table, exit 1; a labelled atom, `13C` or D, counts with its own mass in adducts and pattern); exit codes in the `mol parent --help` text.

- **BioTransformer input**: the card's row "BioTransformer" downloads the input file of `mol biot` (`biotransformer.md`).

## Rules
- Every predicted value says so: `predicted.logp` and `predicted.pka` carry `basis: "prediction"` and the method; pKa is the typical value of each group from the table, never computed. Every automatic choice (default adduct `[M+H]+`, which adducts, SMILES as typed or written) is in `choices`; doubts (charged structure: no adduct) in `warnings`.
- The card keeps the keys of the old parent file (`formula`, `smiles`, `adduct`, `rt`), so the steps that read `parent.json` take a card unchanged (`parent_card.rs` test `the_old_parent_reader_takes_the_card_as_a_parent_file`).
- Every reader of the parent file takes its adduct through `parent_formula::written_adduct`: none written means `[M+H]+`, a name the ion table does not hold is `err.adduct.unknown`, never a fallback.
- Wasm: `parent` is a function of the module `molkit` (`mzlab-mol-wasm`); a module of its own until WASM-JOIN-MOLECULE (`wasm-join.md`).
