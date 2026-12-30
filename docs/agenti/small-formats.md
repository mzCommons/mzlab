# Small exchange formats (`.spc`, GAML, AnIML, `.mea`, mzDB, TotalChrom `.raw`)

Six formats in the `.wasm` module `misc` (TotalChrom, a trace alone, in `traces`), built on `crates/mzlab-lettori/src/exchange/`: `run.rs` is the reader they share (samples, scans, traces, diode array, losses), and a format gives it only what is in the file and a `Layout` that reads the points of one spectrum. No code of another reader is used. The formats were read from their published descriptions and from public files.

An error of these formats is `err.file.exchangeDamaged`, with what does not add up in the detail. A file of another technique (NMR, infrared) is `err.file.notMass`, with its axis or technique.

## `.spc` of GRAMS (`spc/`, id `grams-spc`)
- A header of 512 bytes (version `4B`) or 224 (`4D`, before 1996), then sub-files of 32 bytes and their values. Numbers: 32-bit floats when the exponent is -128, else integers of 16 or 32 bits times 2^(exponent - bits). In the old form the two halves of an integer are swapped.
- X is even between the first and the last value, or written once before the sub-files, or in each sub-file.
- X in m/z: a spectrum per sub-file, its time in Z. X in minutes or seconds: a trace. X in nanometres with Z in time: a diode array. Some programs leave the code of the axis at zero and write its name as text.
- A spectrum with more than one point at m/z 0 lost its masses to an end of zeros: it stays and counts as damaged.
- The directory at the end repeats where the sub-files are: it is not needed. The big-endian form (`4C`) was never met.

## GAML and AnIML (`markup/`)
- `xml.rs` is an XML document as a flat list, tolerant of a cut or a damaged tag: what comes before stays. Both formats need the whole document in memory.
- GAML (id `gaml`): an `experiment` is a sample, a `trace` a detector. Traces per filter repeat the spectra of the whole run: the copies are joined by time and by the text of their arrays, and the filter gives level, precursor and polarity. A `CHROM` trace linked to the spectra is their total.
- The converter for MassLynx writes absorbance as `UNKNOWN`: the values are millionths.
- AnIML (id `animl`): the steps with one test sample are one run. A table over m/z is a spectrum, and its time is that of the point of the parent step it names. The `length` of a table is not to be trusted.

## `.mea` of G.A.S. (`mea.rs`, id `gas-mea`)
- GC-IMS (FlavourSpec): no mass is measured. Lines `name = value [unit]`, a zero byte, then a row of 16-bit integers over the drift time for each moment.
- A row takes (`Chunk averages` + 1) × `Chunk trigger repetition`.
- It opens as traces: the sum of each row, its highest point, the reactant ion peak, and the flows and pressures. The map over drift time and retention time is not shown.
- `.mea.gz` (`mea/gz.rs`, id `gas-mea-gz`, app and CLI): inflated as a `.mzML.gz` is, then the same reader. The page inflates it into its storage first, as a `.mzXML.gz` (`readers-open.md`), and the module `misc` reads the `.mea`. A public one, read with both, gives the mzML of its `.mea` byte for byte.

## mzDB (`mzdb.rs`, id `mzdb`)
- An SQLite database, read with the reader of the Bruker files (`bruker/sqlite_min`). `bounding_box` has the points in blocks: a slice of m/z of a few spectra in a row. A block says the number of each spectrum and of its points.
- A spectrum with fewer points than it declares (`data_points_count`) is counted as incomplete when it is read, also when the database itself looks sound: ask `losses` after the spectra. Opening does not read the blocks for this.
- A spectrum whose `data_encoding_id` names no encoding cannot be read: it is counted as lost.
- A block whose spectrum the file does not list, or with a point at m/z 0, was never written: every spectrum is then read once, and the ones short of points are counted.
- The column `bb_first_spectrum_id` does not always name the block with the first points: blocks are found by the number written inside them.
- The time comes from the fragment of mzML of the spectrum, since the column has 32 bits.
- Packed points (`compression` other than `none`) are refused.

## `.raw` of TotalChrom (`totalchrom.rs`, id `totalchrom`)
- The signal of one detector of a PerkinElmer gas chromatograph (FID, TCD), and nothing of Thermo: it starts with `PENX`. Numbers are big-endian. A text has its length before it and zeros up to a multiple of four.
- Head: who made the run, where and when, operator, sequence, autosampler, length of the run (f64, minutes, rounded to 32 bits), count of the points, channel, paths of the run and of the methods. Then the count again and the points, i32. Then the method, with a description, notes and the model.
- A moment is written twice: seconds since 1970, and day and month from zero with the time on the clock of the computer. The second one is used.
- The first point is placed at zero: no file says it. The points per second are the count over the length, a whole number in every file met.
- The unit of the points is not in the file: the trace has none.
- The page tells the file from its first bytes and gives it the ending `.penx` (`openFormats` in `upload-helpers.js`), because by its name `.raw` goes to the module of Thermo. The reader puts `.raw` back.
- When every byte after the points is zero, the zeros that end the points are a part a stopped download left blank: they are left out and counted as lost.
- Settings of the oven, the injector and the detectors follow as keywords (`RATE`, `RANGE`, `RAMP`): not decoded.

## Checks
- `tests/exchange.rs`, `reader_mutations.rs` and the fuzz target `lettori_exchange` use `tests/common_exchange`, one invented run written in every format. `tests/test_lettori_parita_exchange.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_exchange.py`.
- Public files read again by a separate program, all equal: 1,198 spectra of `.spc`, 1,152 of GAML, 34 of AnIML, 48 of mzDB, 45 chromatograms, the sums of a `.mea`, and the 47 traces of a public set of TotalChrom runs.

## Pfeiffer Vacuum Quadera (`.qmp`, reader `pfeiffer-qmp`)

Open the measurement file directly on the site or desktop, pass it to the MCP file tools, or run
`mzlab-cli file convert invented.qmp --out converted`. The companion text export is optional.
The reader recognizes the 29-column measurement history in a Jet 4 database. It joins blocks by
component and sorts each channel independently. The first recorded point across all channels
sets time zero. Divide the difference in 100 ns ticks by 600,000,000 for minutes in mzML,
or by 10,000,000 for seconds in the text export. Compare each channel separately, including
its last point. No interpolation or rounding is applied to the stored currents.

A mass summary identifies a current by its final timestamp and value. Only unique matches
receive a mass. Other channels retain their component number. Current is in amperes and
voltage in volts. Instrument settings and display layout are omitted. Damaged rows, partial pages and missing
declared records count as losses. Complete rows on a partial page remain readable. A missing
whole page can be detected from the allocation map or a row deficit. Without surviving evidence
it is indistinguishable from a shorter file. Known damaged channels count once per component.
If no affected component can be identified, the warning does not establish a channel count. Unsupported schemas and files exceeding the reading limits fail.
