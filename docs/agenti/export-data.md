# Export all my data (inventory of what the app saves in the browser + ZIP writer)

All of the user's work lives in THEIR browser; the export gathers it into a single `mzlab-dati-<date>.zip` downloaded locally (nothing leaves the computer). Storage names: `docs/agenti/data.md` ("Key inventory"), `mzlab/web/nomi.js`.

## ZIP writer (Rust)
- `crates/mzlab-core/src/zip.rs`: `zip_stored(&[(name, bytes)])` writes a "stored" ZIP (no compression, no dependency, no ZIP64: at most 65535 entries and 4 GiB; the streaming ZIP64 writer of `file pack` is `zipstream.rs`, `file-pack.md`), UTF-8 names (bit 11), fixed DOS date 1980-01-01 (deterministic archive), CRC-32 IEEE. `zip_packed(packed)` builds it from a single buffer: per entry `u16` name length, `u32` data length (little endian), name, data.
- In the engine (`crates/mzlab-wasm/src/zip.rs`): `zip(packed) -> Vec<u8>` (a single read; the worker passes the returned buffer, a new copy of the exact length, without copying it again).
- Reading: `unzip_stored(zip)` rereads a "stored" ZIP (CRC checked, unsafe names and entries sharing bytes rejected: empty, leading `/`, `\`, NUL, `..`, two entries on the same bytes (`zip: entries overlap`: a "stored" archive keeps each byte once, so expansion cannot exceed the file); it also applies to archives from other writers, but it reads neither compressed entries nor ZIP64); `unzip_packed` returns it in the buffer of `unpack`. In the engine: `unzip(zip) -> Vec<u8>`. Tests in the Rust tests `zip/tests.rs` (it also rereads `py.zip` written by Python).
- Tests: `cargo test -p mzlab-core zip::` (known CRC, empty archive, file fingerprint) and `tests/test_zip_stored.py` (the Rust test with `MZLAB_ZIP_OUT=<folder>` writes 0 files, an empty file, 4 files with 70 000 bytes and a non-ASCII name; Python rereads them with `zipfile` byte by byte and with `unzip -t`).

## Who makes a copy
- **The notice at the old address** (`tools/moved_stub`, `org-move.md`): "Save a copy of my work" imports `esporta-dati.js` and the engine from the new site and packs what the old address holds. `collect({ look: true })` only reads: no upgrade, no migration, nothing deleted; a legacy `qqq_lab` is read where it is.
- **A restore**, before it replaces anything (`mzlab-dati-before-<date>.zip`, without the saved libraries).
- Settings has no button for it: the "Data and privacy" group was removed on 1 November 2026 (`e2e_impostazioni_senza_dati`).
- `mzlab/web/esporta-dati.js`: `collect()` (localStorage, IndexedDB `mzlab_lab` in the stores `kv` (only the record `notebook`), `user_lists`, `molecules` as JSON with binaries in base64, OPFS `librerie/`), `manifest()`, `pack()`, `run()`. A last flush of the notebook that no engine confirmed (`mzlab.nbpending`) takes the place of the stored one when it is newer.
  `esporta-dati-worker.js` calls `zip`/`unzip` of the engine. The file is `mzlab-dati-<YYYY-MM-DD>.zip` with `manifesto.json` first (format `mzlab-dati/1`, version, date, `files` with bytes and meaning, `excluded` with reason), `localStorage.json`, `indexeddb/<store>.json`, `opfs/librerie/…`.

## Restore a copy
- Opened like any .zip, by drop or by choice (in Firefox and Safari by drop: the list of `#pick` is kept short, `tests/test_browse_accept.py`): `zip-open.js` knows it by its first entry (`manifesto.json`) and calls `open(file)` of `importa-dati.js`. Site only: the app keeps its work in its own folder and the move of the site did not touch it.
- `plan()` accepts only the format `mzlab-dati/1`, keeps a localStorage key only if it belongs to mzLab and is not secret, run-time or development (same rules as the export) and a record only if it is one of the user's. What the manifest lists and the archive lacks, or could not be read when the copy was made, is named in the dialog.
- The dialog `#impdlg` says what is replaced. On "Restore" (`#uip-import-go`) the present work is downloaded, then `apply()` stops the saves of the page (`QQ_RESETTING`: its notebook would land over the restored one), writes localStorage and all IndexedDB stores in one transaction (a failure puts everything back), then the libraries (each under a temporary name first), and the page reloads. Library files that could not be written are named and the page waits for the user.
- Lists, molecules and libraries of another id or name stay; the notebook is replaced whole.
- Test: `tests_e2e/e2e_work_copy.py`.

## Collection rules
- **Included**: everything the user creates: preferences and views (localStorage `mzlab.*`, `mzlab-theme`, `mzlab-labels`; the old `qqq.*` only if the matching `mzlab.*` is absent), notebook, user lists, molecules, spectral libraries, session. mzML/raw files and the indexes (`idx/`, `tiles/`) are NOT included unless already saved by the app as user data: they can be rebuilt from the original files.
- **Excluded, listed in the manifest with the reason**: secrets (every key whose name contains `token`, `key` or `secret`; the assistant key is never saved, it lives only in the `llm/trasporto.html` iframe); run state (`mzlab.nbpending`, `mzlab.run`, `mzlab.launches`, `mzlab.migrated`, `mzlab.memProbe`, `mzlab.memBudget*`, `mzlab.memLevel`, `mzlab.kprefetch`, sessionStorage); app caches (Cache API `mzlab-app-*`, `mzlab-big-*`, service worker); development and admin flags (`mzlab.admin`, `mzlab.dev.*`).

## Inventory
| Where | Key / name | Meaning | Format |
|---|---|---|---|
| localStorage | `mzlab.prefs` | general preferences | JSON object |
| localStorage | `mzlab.lang`, `mzlab-theme`, `mzlab-labels` | language, theme, chart labels | string |
| localStorage | `mzlab.a11y` | reading aids and accessibility settings | JSON |
| localStorage | `mzlab.session` | open files and panels (session) | JSON |
| localStorage | `mzlab.peaks`, `mzlab.calc`, `mzlab.map`, `mzlab.ordine`, `mzlab.pca`, `mzlab.pfas`, `mzlab.profile`, `mzlab.fair`, `mzlab.flgrp`, `mzlab.tunit`, `mzlab.kmd`, `mzlab.qaqc`, `mzlab.reference`, `mzlab.blank`, `mzlab.comp`, `mzlab.infg.frag` | choices of the Data views | JSON or string |
| localStorage | `mzlab.bar.side`, `mzlab.bar.lr`, `mzlab.bar.hr`, `mzlab.bar.hint`, `mzlab.bench.info` | sidebar layout and notices already seen | string / JSON |
| localStorage | `mzlab.lib.thresholds`, `mzlab.lib.folder`, `mzlab.lists.active`, `mzlab.contaminants`, `.esclusi`, `.on` | chosen libraries, lists and contaminants | JSON |
| localStorage | `mzlab.draw.font`, `.riquadri`, `.strumenti`, `mzlab.pal.recent` | Draw page: font, panels, tools, recent colours | JSON |
| localStorage | `mzlab.tour.lr`, `mzlab.upd.last`, `mzlab.upd.seen`, `mzlab.rel.last`, `mzlab.rel.seen`, `mzlab.reset.note`, `mzlab.logo.gold` | tour, update notices already seen | string / JSON |
| localStorage | `mzlab.llm`, `mzlab.llm.consensus` | assistant: settings and consents per provider (no keys) | JSON |
| localStorage | `mzlab.attributio.reviewer`, `mzlab.tabui.*`, `mzlab.pipeline.draft` | admin: reviewer and decisions (not exported from the students' interface) | JSON |
| IndexedDB `mzlab_lab` | `notebook`, `kv` | notebook; key-value pairs | objects |
| IndexedDB `mzlab_lab` | `user_lists`, `molecules`, `manifest` | user lists, molecule store, list of files in OPFS | objects |
| IndexedDB `mzlab_lab` | `files` | files saved by the old engine (fallback only) | blob |
| IndexedDB `mzlab-libs`, `mzlab-libdir` | `lib`, `h` | spectral libraries and folder pointed to without OPFS (fallback) | blob / handle |
| OPFS | `librerie/` | saved spectral libraries (`<id>.mzlib`) | binary |
| OPFS | `mzlab/` (engine root), `idx/`, `tiles/`, `conv/`, `export/` | imported files, indexes, maps and conversions: rebuildable | binary |
| Cache API | `mzlab-app-*`, `mzlab-big-*`, `mzlab-libs` | offline copy of the app | HTTP responses |
| sessionStorage | `mzlab.run`, `mzlab.phone*`, `mzlab.unopen`, `mzlab.tour.step` | state of this run | string |

Note: keys and folders are read BY NAME from the browser (like `reset.js`, no fixed list): the table explains the families, the collection takes everything that starts with `mzlab`/`qqq` minus the exclusions.

## Chunked exports (`export-pezzi.js`, `export-worker.js`)
- All text exports go through `dl(name, text, type, prov)` (`explore.js`); `text` is a string, a `Blob`/`Uint8Array` or an iterable (possibly async) of chunks (strings, `Uint8Array`, `Blob`).
- A string or `Blob` under 8 MB and an iterable that ends under 8 MB are saved with `saveBlob` as a whole `Blob`; beyond that, `EXPORT_PEZZI.save` (`export-pezzi.js`, ES module loaded with `loadScript()` at the first large or iterable export, outside the start-up list) writes the chunks with `export-worker.js` into OPFS `mzlab/export/<id>` (`createSyncAccessHandle`, chunks of about 1 MB, one acknowledgement message per chunk) and downloads the `File` read from there. Same bytes: strings are UTF-8 and a surrogate pair is never split between two messages.
- Without OPFS or `Worker` the chunks are collected in memory and a `Blob` is saved (`save` returns `false`). Write error (space, storage): notice `export.stream.fail`, no file.
- Provenance (`provenance/1`): CSV/TSV carry the `# mzLab …` line first; on an iterable the line is prepended to the first chunk, identical; `prov === false` does not write it.
- Cleanup: the file in `export/` is removed 10 minutes after the download starts (`drop`); at the first load of the module `clean` removes files older than 1 hour. The download URL stays valid for the same 10 minutes.
- Whoever produces a lot of text passes a generator: MGF/MSP of all MS2 (`piecesOf` in `workflow.js` asks the engine, `.wasm` or app, for chunks of spectra: the bytes of `mzlab-cli spectrum export`).
- Table files (`full*`, `quant`, `csv_semicolon`, `xlsx_rows`, `mztab*`): one `_to` writer (`export.rs`, pieces of 64 KiB) feeds the `.wasm` `export_table` sink (site), the flow steps `export.table_csv`/`export.mztab` (`flow_export::export_file`: straight to a `.part` file, hashed on the way, CLI and app Flow) the app's `feat/table` `export` and the `String` of `table_file` (tests); same bytes (`flow_export_tests.rs`, `feat_export_tests.rs`, `tests/feat_table_node.js`).
- App `feat/table` `export` (`feat_export.rs`): to a temporary file hashed on the way, answer `{bytes, sha256, part}`; the page reads it by 8 MiB ranges (`export_bytes`) and drops it (`export_drop`); at most 4 parts are kept.
- Test: `tests_e2e/e2e_esporta_pezzi.py` (byte by byte on small sources, 9 MB with a cut surrogate pair, 210 MB in chunks with SHA-256).
- mzFinder (`TP_Mine/js/`): the exports go through the same `dl()` (`window.dl`): `G.dl` in `28_`, `30_`, `38_`, `42_`. A large string (full CSV, MGF, SIRIUS) beyond 8 MB goes to OPFS; the report ZIP (`zipStore`) and the engine strings stay in memory until the engine hands them over in chunks.
- In the app the table files reach `dl()` as the app's pieces (`tableFile` of `feat-desktop-pool.js`); the Excel rows and the FBMN zip join them (`PIPEX.blobOf`).

## Settings are kept by themselves
Owner rule (9 Dec 2026): a setting is never lost at close or restart and never asks; only work (drawings, tables) asks. `tests/settings_kept.json` classifies every storage key the page code names (`setting`, `seen`, `work`, `run`, `admin`, `dev`); `tests/test_settings_kept.py` fails on a key that is not listed (and on a listed key no code names), so a new setting needs its place and kind.

`tests_e2e/e2e_settings_kept.py` changes theme, tint and font, reloads and checks all three. Not covered by the pin: a control that keeps its value in a variable only; the runtime probe of every panel option is a queue row.
