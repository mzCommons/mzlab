# A `.zip` that holds spectrometry files (`file unzip`, ZIP-OPEN)

A `.zip` opens like the files inside it, on the site, in the app and on the command line, with ONE code: `crates/mzlab-core/src/zipread.rs` (central directory, plan, inflate, checks).

## What is kept
- Files the readers know: `.mzML`, `.mzXML` (also `.gz`), `.mzData` (`.mzdata.xml` too), `.mzMLb`, `.mz5`, `.imzML` + `.ibd`, `.mzPeak`, `.raw`, `.wiff` + `.wiff.scan`, `.cdf`/`.nc`, `.lcd`/`.qgd`, `.dam`; and EVERY file inside a folder named `*.d` or `*.raw` (kept together); and the `fid` and `acqus` of a Bruker flex sample (`flexname.rs`). Everything else is left out and counted (`ignored`). `__MACOSX/` and `._*` are never kept.
- Name shown (`display_name`): a file of a `.d`/`.raw`/flex sample folder keeps its path from that folder (`S1.d/AcqData/MSScan.bin`, like a picked folder); any other file is its own name. Two kept files with one name (case ignored) are `err.zip.duplicate`.
- An archive of the content of a vendor folder (`AcqData/…` or `_FUNCnnn.DAT` at the root), or of a folder without its suffix, gets the `.d` or `.raw` folder back before the plan (`zipread/bare.rs`): at the root it takes the name of the archive. So `unzip` takes that name.
- A `.zip` under the name of a run (`S1.raw`, `S1.d`, `S1.wiff`, told by its first bytes: `zipread::named_as_run`) opens the same way on the site (`openFormats`, `upload-helpers.js`) and in the app (`opening::is_zip`). The commands that read a file answer `err.file.renamed` with `file unzip` as the next step; `file unzip` takes it as it is.
- The export of a UNICORN run has no known file in it: the archive itself is the run, written whole as `NAME.Result` (`zipread/result.rs`, `traces.md`).
- No known file: `err.zip.noKnown` ("This .zip holds no mass-spectrometry file we know: a.txt, b.csv, c.pdf").

## Checks (all before or while writing; a file is kept only when whole)
- Stored (0), deflate (8) and Deflate64 (9, `zipread/inflate64.rs`, feature `deflate64`: Windows packs a file over 2 GB with it) entries, ZIP64. Encrypted or another method: `err.zip.unsupported`. Names with `..`, absolute, `:` or NUL: `err.zip.unsafe` (the whole archive is refused). Bad directory or cut: `err.zip.bad`. Entries that overlap: `err.zip.bad`.
- Bombs: an entry that declares more than deflate can give (1032 x its packed size, 29,128 x with Deflate64) or that inflates beyond its declared size is `err.zip.bomb`, stopped within 64 KiB; the kept files may not inflate to more than the limit (`err.zip.tooBig`; native default 64 GiB, `--max-bytes`; the site uses 90 % of the free room of the browser storage).
- Density: below that limit, kept files that inflate to more than 4 GiB AND 250 times their packed size are `err.zip.dense` (measured on synthetic mzML: 182 times at most, every intensity zero); `--max-bytes` lifts this rule, and an `.mzML.zip` opened as one file has it too.
- Room: CLI and app ask the disk for the room before the first file (`FileSink::room`, `err.run.output`; not on Windows, where the write error stops the run).
- Size and CRC-32 of each entry are checked: `err.zip.crc`.
- Without `--force` an existing file is `err.pack.exists` before anything is written.

## Where
- CLI: `mzlab-cli file unzip FILE.zip --out DIR [--max-bytes SIZE] [--dry-run] [--force] [--json]` (`unzip_cmd.rs`; document `unzip-run/1`, `docs/schemi/unzip-run-1.json`; exit 0 done, 1 no known file or over the limit, 2 usage, 3 damaged or unsafe, 4 not found, 6 output exists or cannot be written). `--dry-run` lists what would be written. Files already written stay when a later entry fails.
- App (`mzlab-desktop`): `State::pick_zip` (`zip_pick.rs`) inflates into `mzlab-zip-<pid>/` of the system temp folder (noted with its archive in `zips.json` of the data folder, `zip_back.rs`: the last session names the `.zip`, and reopening it unpacks again a folder that is gone; folders older than a day are removed at the first zip of a run) and registers the files like a picked folder. It sits in `register` (`pick.rs`): the file dialog, a drop on the window and the command line all pass it. A zip that fails comes back as a stand-in with `err`, which the shim turns into `mzlabZipError`.
- Site: manifest key `zip` of the lazy `.wasm` `pack` (`crates/mzlab-pack-wasm/src/zip.rs`). `zip-worker.js` reads the archive with FileReaderSync and writes into `conv/gz~<page>~<n>.zip` through sync handles; `zip-open.js` (`shell.js zipToFiles`, first step of `upload0`) turns them into Files with their folder (`CartCarica.setDir`) and a failure into one line of the batch notice. At most 1024 files per archive; the temporary files go when no load is running, and `gzClean` removes the ones of a closed page.
- A `.d` or Waters `.raw` folder of the archive, or a Bruker flex sample, becomes one run, as a dropped folder does: `zip-open.js` on the site, `CartCarica.give` in the app.
- A `.zip` inside a chosen or dropped folder opens too: `CartCarica.split` keeps it on the site, `State::pick_tree` replaces it with its files in the app (not one inside a `.d`/`.raw` folder). `file convert FOLDER` reads no archive: with nothing else to convert it names the first one and `file unzip`.
- Tests: `zipread/tests.rs`, `tests/test_parita_zip.py` (wasm through Node = CLI, same document and same files, byte for byte), `crates/mzlab-desktop/tests/zip_pick.rs`.
- Not done: `.zip` inside a `.zip`, `.7z`/`.tar`, encrypted archives; the e2e of the page drop (the worker needs a real browser: `tests_e2e`).
