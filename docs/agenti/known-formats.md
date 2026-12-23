# Known file versions (`known-formats/1`)

`crates/mzlab-core/data/known-formats.json` lists, for each vendor format, the marks of a version a reader can meet (Thermo version, SCIEX scan block, Bruker schema and compression, Agilent field types, ...) and the instrument models with a real file. It answers one question: has mzLab met this before? Issue #7590.

- Source: `libreria/compatibilita/versioni.csv` and `modelli.csv` of the private repository. `python3 tools/known_formats.py write` makes the list, `check` compares it. Only format, mark, value, state and model come out. Never edit the JSON by hand.
- States: `known` (a real file verified it), `nearest` (read with the closest layout, no file seen), `unseen` (no layout to try). `and_above` = this value and every higher one.
- The readers do not load the list: they keep their own constants (`VERIFIED_VERSIONS`, `VERIFIED_AS`, `VERIFIED_MAX`, `NEWEST_SCHEMA`), and `crates/mzlab-lettori/tests/known_formats.rs` fails when the two disagree. A version learned = the row in the register, `write`, the constant.
- A version outside the list that still reads is told as `meta.versionGuessed` in `method/1.warnings` (`version_guess::Guess`, one entry for every maker). Beside the sentence the entry has `version`: `format`, `mark`, `found`, `read_as`, with the names of the list. A cut or damaged copy is not a new version.
- `read_report.version` of `file info`, `file convert --json` and the site modules (`readers::report::of_reader`) is the first of those entries, `null` when every version is known. A file that cannot be read has the number in the error (`err.file.rawVersion`: `version`, `read_as`, `check`).
- An instrument a file does not name, or names with a generic word, is «not declared», not new.
- The page asks once per version: `new-file-watch.js` (loaded by `shell.js` with the first maker's file) reads the entry from `api/metodo`, the read report of a converted file or the refused file's error, and loads `new-file.js`, the dialog, only for an unverified version. "Info" posts the text shown to the feedback Worker, "Whole file" opens the form of `DIAG.OFFER`. Tests: `e2e_new_file`, `rpc_metodo_tests.rs`.
