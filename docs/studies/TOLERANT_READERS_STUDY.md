# Tolerant readers: what mzLab does with a file it only partly understands (study, 11 Dec 2026)

Owner's request (11 Dec 2026): when part of a file cannot be read (a new Orbitrap, a new format version, a new source, unknown blocks), mzLab still shows what it understands and says clearly what is missing. It extends the rule of READ-PARTIAL-ALL (cut or damaged files are flagged and opened with what is readable), which covers files that end early; this study covers files that are whole but differ from what the readers know. Method: public sources and observation only, no decompiling. Library files were copied to a temp folder and altered by hand; nothing of them is in the repo, and no value read from them is written here.

## Method
Each case is a copy of one library item (`tools/library.py`) with one change, converted with `mzlab-cli file convert --json` (release build of main at 298b038). For the cases that convert, the mzML was compared item by item with the clean file's (the `index` attribute ignored, since it shifts when an item is left out). mzML inputs cannot be converted, so they were opened with `file index` and `raw ms2 list`. "Junk" means 4 KB of `0xAB` (256 B in Agilent binaries, 64 B in the SCIEX scan file) written at the stated fraction of the file.

Outcomes: **opens** (same data, exit 0), **partial** (items left out and counted, exit 3), **refused** (whole file, exit 1 or 4), **silent** (data changed, exit 0, no warning).

## Results

| case | library item | change | outcome |
|---|---|---|---|
| T1 | Thermo full scan `06c311d0aa3a3efa` | format version 64 changed to 65 | refused, `err.file.rawVersion` |
| T2 | same | version changed to 67 | refused, `err.file.rawVersion` |
| T3 | same | junk at 97 % | **silent**: a few scans changed |
| T4 | same | junk at 50 % | refused: one scan with m/z out of order fails the mzML check (`err.file.mzmlInvalid`) |
| T5 | same | junk at 10 % | refused, same cause |
| T6 | same | junk at 2 % | partial: all scans but a few, `warn.raw.damaged` |
| S1 | SCIEX EMS `c7328dc242806db7` | one scan block with version 4 | partial: all but one, `warn.wiff.damaged` |
| S2 | same | every scan block with version 4 | refused, `err.file.wiff` "scan block version 4" |
| S3, S4 | same | junk at 30 % and 50 % of the `.wiff` | opens, same data (the junk hit structures not read) |
| S5 | same | junk inside one scan block | partial: all but one |
| A1 | Agilent DDA `7c00da902b02159c` | `MSScan.xsd`: one field type unknown | refused, `err.file.agilent` "unknown type" |
| A2, A3, A6 | same | `Devices.xml`, `Contents.xml`, `acqmethod.xml` not XML | opens, the file named in `meta.notDecoded` |
| A4 | same | junk in `MSScan.bin` | partial: all but one, `warn.file.damaged` |
| A5 | same | junk in `MSPeak.bin` | **silent**: one scan changed |
| H1 | Shimadzu MRM `b187ac651efd547c` | junk at 50 % | **silent**: about a quarter of the traces changed |
| H2, H3 | same | junk at 10 % and 90 % | opens, same data |
| M1 | mzML `09aa5abb2b81d5a6` | unknown element and unknown cvParams | opens |
| M2 | same | `version="1.2.0"` | opens |
| M3 | same | one array with an unknown compression term | **silent** (by code: `mzml/build.rs` ignores the term and decodes the compressed bytes as floats) |
| M4a | same | four characters written over one empty `<binary>` (XML broken) | refused, `err.file.xml` |
| M4b | same | junk inside one base64 array | opens, no warning (not checked at point level) |
| M5 | same | every index offset wrong | opens (the reader does not trust the index) |
| M6 | same | unknown compression term on every array | refused with a misleading key, `err.file.mzmlLengths` |
| B1 | Bruker TDF `f9b30ee34c2e72d5` | `TimsCompressionType` 2 changed to 3 | refused, `err.file.brukerDamaged` "unknown compression type" (after a long run: the error comes at the first frame read for the mzML) |
| B2 | same | an extra column in `Frames` and an extra table | opens, same counts |
| B3 | same | `SchemaVersionMajor` 3 changed to 9 | opens, same counts, no word that the schema is newer than any seen |
| B4 | same | junk inside one frame of `analysis.tdf_bin` | partial: the spectra of that frame left out and counted, `warn.file.damaged` |

## What already works
- Per-scan damage is left out and counted in most readers (`readers::Skips`, `Losses`, exit 3): T6, S1, S5, A4.
- Secondary structures that fail are skipped with a note: Thermo logs and analog traces (`Warning::Skipped`), Agilent XML files and Bruker, Shimadzu and Waters parts (`meta.notDecoded`), Waters functions with an unknown record width.
- The mzML reader ignores unknown elements, terms, a newer version and a wrong offset index.

## Where a reader gives up all or nothing
1. **Format version** (Thermo T1, T2): any version outside 57, 63, 64, 66 is refused, even when the layout is the same. This is the case of a new Orbitrap or Xcalibur. Row RAW-VERSION-NEAREST.
2. **One implausible scan stops the file** (T4, T5): the reader decodes it, and the mzML check at the end refuses the whole conversion. Fixed in the study's PR (below). A NaN in one row of an index still stops the read: SILENT-DAMAGE-CHECKS.
3. **A new block version, field type or compression everywhere** (S2, A1, B1). Row VERSION-NEAREST-OTHERS.
4. **One broken XML element** (M4a). Row MZML-XML-RESYNC.

## Silent changes (the worst outcome)
T3, A5, H1 and M3 change data with no word (H1 did leave a note, "records not decoded", among the routine notes of undecoded parts, with exit 0); B3 reads a newer schema without saying so (the data were the same here, but nothing would flag it if they were not). A refusal is visible; a silent change gives the user numbers that are not in the file. Three are fixed in the study's PR (below); T3 is row SILENT-DAMAGE-CHECKS.

## Proposed common design
1. **Skip by length.** Every container that states the length of its blocks (SCIEX scan blocks, Bruker frames, Thermo packets and the run header addresses, OLE streams, XML elements) skips an unreadable block and goes on. The readers already do it where the length is known; the gaps are listed above.
2. **Nearest known version, then plausibility checks.** An unknown version or type is read with the nearest known layout. Checks decide: RT ascending and inside the run's range, scan numbers inside the declared range, block sizes consistent with the next offset, m/z inside the method or event range, finite values, MS level 1 to 10. Pass: the data open with a warning naming the version found and the layout used. Fail: that structure is skipped, or the file is refused with the failed check named. This replaces Thermo's "verified versions only" rule (`robust.rs`), which refuses a sound file to avoid unchecked values; the checks give the same protection without hiding the data.
3. **Two levels of reading.** Minimum: the scan list, RT, TIC and the points. Details: method, trailer, logs, UV, analog traces. A detail that fails never stops the minimum; the minimum failing on one scan never stops the others.
4. **One read report** (`read-report/1`): percent of items read, version found and layout used, one entry per structure (`read`, `skipped`, `not_decoded`, `assumed`), losses. The same JSON in site, app and CLI; a short chip on the file in the interface with the list in the tooltip; a userParam in the mzML. Today the same facts are spread over `Losses`, `meta.notDecoded`, `not_carried` and `method/1.warnings`, and `file info --json` shows no losses. Row READ-REPORT-ONE.
5. **"Donate this file"** in the report when a version was guessed or a part was not decoded: the file that would teach mzLab the new layout reaches the library.
6. **A sweep that keeps this true.** `python3 tools/tolerance_sweep.py run` rebuilds the cases from the library after every reader change and flags `silent` outcomes; `table --write` regenerates `docs/reader-tolerance.md`.

## Fixed in the study's PR
- `readers::plausible`: a scan whose m/z array has a negative value, goes back down, or repeats one value more than four times in a row is `err.file.scanImplausible` in the guard every reader goes through (`readers_finite.rs`): left out and counted, exit 3. T4, T5 (were refused) and A5 (was silent) are now partial.
- mzML: an array whose decoded count differs from the spectrum's `defaultArrayLength` was `err.file.mzmlArrayLength`; since MZML-DAMAGED-SPECTRA that spectrum opens with no points and is counted (`warn.file.damaged`) (M3 was decoded as noise; M6 had the misleading `err.file.mzmlLengths`).
- Shimadzu: records that do not decode are losses (`warn.file.damaged`, MRM cycles when the file has no scans), exit 3. H1 is now partial.
- `tools/tolerance_sweep.py` and the generated `docs/reader-tolerance.md`.

## Queue rows (in `docs/coda/CODA-2.md`)
RAW-VERSION-NEAREST, MZML-XML-RESYNC, READ-REPORT-ONE (after READ-PARTIAL-ALL), VERSION-NEAREST-OTHERS (after RAW-VERSION-NEAREST), SILENT-DAMAGE-CHECKS (after READ-REPORT-ONE: the Thermo trailer case T3, the mzML checksum, a NaN in one index row). Prompts in `docs/coda/prompt/`.
