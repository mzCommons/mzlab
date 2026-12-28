# Elementar and Isoprime archives (`.iarc`)

`crates/mzlab-lettori/src/iarc/` (feature `hdf5`, in the `.wasm` module `aperti`). Registry entry `elementar-iarc`. ionOS and IonVantage are the programs of the isotope-ratio instruments of Elementar and Isoprime. The format is not public. The layout was worked out from one public file. Its traces were compared with those that isoreader (GPL) gives. No code of it is used.

## File
A zip with one file for each acquisition of a gas and XML documents. The first line of a document says UTF-16, but the bytes are UTF-8 with a mark: the mark decides (`bags.rs`).

| Member | What | Read by |
|---|---|---|
| `<n>.hdf5` | the points of one gas | `points.rs` |
| `Task_<guid>` | one line of the sequence: name, dates, values typed by the analyst, its data sets | `task.rs` |
| `Method_<n>` | the names of those values | `task.rs` |
| `ProcessingList_<n>` | the ratios of each gas and the results of each sample | `list.rs` |
| `Info` | version of the program | not read |

- **Points**: a table `DataSet` of numbers of 8 bytes, one row for each scan: `Scan`, then `Beam1` to `Beam4`, one for each collector, in ampere. The attribute `Species` is the gas. Each row is a chunk of its own.
- **Time**: the file has none. A data set of the task has a start and an end. The rows are spread evenly between them: scan · (end - start) / rows. isoreader does the same.
- **Data sets**: those of the type `Acquire` have points. The others are results and signals of the elemental analyser, and the archive does not hold their points.
- **Masses**: only the labels of the ratios give them. `45/44` with numerator `Beam2` and denominator `Beam1` means m/z 45 on `Beam2` and 44 on `Beam1`.
- **Results** (`list.rs`): a value has a GUID in place of a name. The list declares most of them (`MeasuredFieldGuid`, `RatioValueGuid`). Two gases can use one GUID for different values, so they are looked up in their gas. Three GUID that no list declares were identified from the points: scan of the top, height in nA, area in A s. A value with an unknown GUID is left out.

## What is written
- A task is a sample. Samples are in the order they were run. A task without an acquisition (a pause) is left out.
- A collector of a gas is a chromatogram of kind `SIC`, with the id `SIM SIC Q1=45 name=CO2`, in nA. A collector without a mass keeps its name, `SIM SIC transition=3 name=N2 Beam4`. No spectra.
- Time zero is the start of the first gas of the sample. The second gas starts later on the same axis.
- `method/1.fields`: `iarc:sequence` (values of the analyst, texts marked `identity`), `iarc:peak <gas> <n>`, `iarc:elements` (amounts of the elemental analyser), `iarc:<gas>` (mass of each collector, H3 factor when applied), `iarc:run`.
- mzLab does not compute delta values. It shows the ones in the file.
- The points of a sample are read when it is asked for.

## Damaged and cut files
- A cut archive has lost its list of members. They are found one after the other, and every sample says that the end is missing (`meta.truncated`).
- Points that no task names open as a sample of their own, `9.hdf5`, against the number of the scan. The masses come from the processing list when there is only one.
- A missing or damaged `.hdf5` is named in the warnings, and the other gas stays. A damaged document is named too.
- An archive with no points is `err.file.iarcDamaged`.

## Checks
- `tests/iarc.rs`, `reader_mutations.rs` and the fuzz target `lettori_hdf5` use `tests/common_iarc`, a writer with invented numbers. Its tables come from h5py (`tests/hdf5_fixtures.py`). `tests/test_lettori_parita_iarc.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_iarc.py`.
- One public file (an elemental analyser with N2 and CO2) against isoreader: every trace it keeps has the same values, times within 1 µs. All collectors equal a separate reading with h5py.
- Not seen: files with H2, CO or SO2, more than one processing list, runs of a gas chromatograph or of a dual inlet.
