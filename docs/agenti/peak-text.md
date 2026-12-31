# Spectra saved as plain text (MGF, MS1 / MS2, DTA, PKL, two columns)

`crates/mzlab-lettori/src/peaktext/` (feature `peaktext`, in the `.wasm` module `misc`). Registry entry `peak-text`, extensions `.mgf`, `.ms1`, `.ms2`, `.dta`, `.pkl`, `.xy`, `.txt`. For many runs of older instruments these lists are all that is left. No code of another reader is used.

## Which text it is (`kind.rs`, first 64 kB)
- A line `BEGIN IONS`: MGF, whatever the name. A first line `=== "name.dta" ===`: many DTA in one file. Repeat the marker before each spectrum. A blank line alone is whitespace. Without a marker, a second precursor and charge would be read as a peak because both rows contain two numbers.
- `.ms1` and `.ms2` start with a line `H` or `S`. `.dta` starts with two numbers, `.pkl` with three, the last one a charge.
- Else two columns, with up to 60 lines of text above them, and nothing after.
- **Two columns can be anything** (a trace, a UV spectrum, a diffraction pattern). They are a mass spectrum when the text above says `m/z` or `mass` (`TYPE MASSSPEC` of Data Explorer too) and the line right above them names no time and no wavelength; or, with no such words, when the first number is at least 10 and the steps are those of peaks (one more than three times another) or of a time-of-flight profile (they grow).
- All else is `err.file.textNotSpectrum`, which says to write `m/z intensity` as the first line. A wrong guess would show a trace as a spectrum, so the doubt goes to the refusal.
- A `.raw` with the two lines of Data Explorer (`TITLE`, `TYPE MASSSPEC`) is opened as `.xy`: `refusal.rs::open_kind`, and `openFormats` on the page.

A file in UTF-16 with a byte order mark (the "Unicode" of Windows programs) is converted to UTF-8 in memory first, here and in the library parser (`mzlab-lib/src/parse/text.rs`); the file and its SHA-1 stay as they are (#9895).

**One set of rules for every MGF (#10248)**: what a line, a number and a field mean is in `mzlab-core/src/mgf_text.rs`. The run reader takes the lines from it and keeps their places in the file. `mgf_text::read` gives whole blocks, from memory, to the import of feature tables (`mzlab-feat/src/import/mgf.rs`), the review (`attributio/readers/ms2.rs`, `review/propose.rs`) and the SIRIUS export. A new key goes there and nowhere else. `mzlab-cli/tests/mgf_readers.rs` reads one text with all of them and with the library parser.
- The library parser stays apart on purpose: it decides decimal commas over the whole file, shares its fields with MSP and MassBank, drops a block that the next one interrupts and reads `RETENTION_TIME` as minutes.
- The Flow steps that take the MGF of an earlier step (`flow_fbmn.rs`, `flow_chimeric.rs`, `flow_level/extra.rs`, `flow_screen_suspects/evidence.rs`, `background/fragments.rs`) read only what mzLab wrote and keep their own few lines.

## What is read (`book.rs`)
- The file is read in blocks: the index keeps the place of the points, not the points. Points are put in order of m/z. A number may have a decimal comma. What follows the intensity in a line is not read.
- MGF: the key of the Mascot guide first, then what other programs write instead (`mgf_text::Header`). `SCANS`, `TITLE`; every other parameter stays with its spectrum, those before the first spectrum describe the run.
  - Precursor: `PEPMASS` (m/z, intensity, charge; the first of several), else `PRECURSOR_MZ` and `PRECURSOR_INTENSITY`.
  - Time: `RTINSECONDS` (the start of a range), else `RTINMINUTES`. `RETENTION_TIME` states no unit and stays a field.
  - `CHARGE` is one charge (`2+ and 3+` stays a text). Polarity: `IONMODE` / `ION_MODE`, else its sign, else the sign of `ADDUCT` / `ION`.
  - Level: `MSLEVEL` / `MS_LEVEL` as `2` or `MS2`, else 2.
  - Peaks before the first block are the masses of the MS1 of the same spot (GPS Explorer writes them so): one spectrum of level 1.
- MS1 / MS2: `S` (scan, m/z of the precursor), `I RTime` or `RetTime` (minutes), `Z` (charge; two or more lines are two guesses, kept as the field `charges`), `H`.
- DTA: the first line is the mass of the ion with one proton, whatever the charge: the m/z of the precursor is computed from it.
- `scan=N` is the place in the file. The number the file gives is the field `scan`.
- No time in the file: the mzML has none, and the reader says so (`no_times`).

## Damaged and cut files
A line among the points that is not one, or a header value that cannot be read (a charge), counts the spectrum as not read whole (`warn.file.unreadLines`). `warn.file.truncated` is only for a file that stops: an MGF block with no end, or an unreadable last line with no line end. A list with no point stays, empty.

In an MGF the last line of a block with no `END IONS` and no line end is not read: its number may be cut short. Zero bytes (an interrupted copy) cost only the lines and the block they are in; the file still opens and says that lines were not read.

## Where it opens
- By its name: `file convert run.mgf`, "Load file", a drop. **Not from a folder** (`found_in_folders`), and from a `.zip` only when it holds no run (`zipread::peak_list`: `.mgf`, `.ms1`, `.ms2`, `.pkl`): the lists of a run stay beside it and would be read as other runs, and a `.txt` is mostly something else.
- An `.mgf` dropped on the page is a library, as before, unless its spectra have a time and no compound (`drop-biblioteca.js`).

## Checks
- Public files of PRIDE: nine MGF (65,700 spectra) give the same points, precursors, charges and times as MSConvert; eight PKL, an MGF with MS1 masses and a spot of Data Explorer give the numbers of a separate reading of their text. The MS1 and MS2 that MSConvert writes from an example of the site have its spectra and times. Not seen in a real file: DTA.
- `tests/peak_text.rs`, `tests/peak_text_mgf.rs`, `reader_mutations.rs`, the fuzz target `lettori_exchange`, `tests/test_lettori_parita_peak_text.py`, `tests_e2e/e2e_peak_text.py`, all on `tests/common_peak_text` with invented numbers.

## MGF of a whole run (`mzlab-lettori/src/mgf_write.rs`)

- `file mgf`, «MGF (MS/MS)» of the download menus and «Save as MGF (MS/MS)» of an mzML: one writer (feature `mzpeak-write`, module `valida` in the page), the same bytes. It reads an mzML; a vendor file becomes one first.
- One block for every spectrum of MS level 2 or more with a selected ion: `TITLE` (the spectrum title, else the id), `SCANS` (the `scan=` of the id), `RTINSECONDS`, `PEPMASS` (m/z and intensity), `CHARGE` (possible charges as `2+ and 3+`), `IONMODE`, the peaks as stored.
- Compared with `msconvert --mgf` 3.0 on mzML files (30 Dec 2026): the same lines, plus `SCANS` and `IONMODE`. One difference on purpose: a selected ion with no m/z is skipped and counted (MSConvert writes an empty `PEPMASS`).
- A run with no MS/MS spectrum is `err.file.mgfNoMsms`.
