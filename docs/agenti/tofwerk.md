# TOFWERK reader (`.h5` of TofDaq)

`crates/mzlab-lettori/src/tofwerk/` (feature `hdf5`, in the `.wasm` module `aperti`, which has the same HDF5 reader). Registry entry `tofwerk-h5`. TofDaq records the TOF analysers of TOFWERK, sold alone and inside the instruments of other makers (PTR-TOF, icpTOF, aerosol, SIMS). The layout was worked out from public files and public descriptions: no code of another reader and no maker library is used.

## File (`run.rs`)
- One HDF5 file, after a block of 512 bytes of text. The reader takes a `.h5` whose HDF5 signature is at 0 or at 512; without `FullSpectra` and `TimingData` it is refused, because `.h5` is a name of many programs. For the same reason the app does not register `.h5` for a double click.
- A run is `NbrWrites` writes of `NbrBufs` buffers of `NbrSegments` segments. The tables have the dimensions (write, buffer, segment, value).
- `TimingData/BufTimes`: the start of each buffer in seconds. A run stopped inside a write has buffers never measured, with time 0: they are left out. `AcquisitionTimeZero` is a FILETIME in UTC.
- Old files of TofDaq have data layout version 1; files written again by other programs keep links and attributes in a fractal heap (`readers-hdf5.md`).

## Points (`run.rs`, `reader.rs`)
- `FullSpectra/TofData` has the signal of each sample. When it is absent, `SumSpectrum` gives one spectrum for the run. When both are absent, only the traces of the peaks are read.
- m/z from the sample `i`: `MassCalibMode` 0 is `i = p1 · √m + p2`, mode 2 is `i = p1 · m^p3 + p2`. For any other mode the reader uses `MassAxis` as the file lists it. A sample before the time zero has no m/z and is left out.
- `PeakData/PeakData` has the areas of the peaks named in `PeakTable`, in ions per extraction. The unit was checked: an area is the sum of the samples of the peak divided by `NbrWaveforms`.

## What is written
- One measured buffer is one MS1 profile spectrum. With several segments and one block, each segment is a spectrum of its own, `TofPeriod · NbrWaveforms` after the one before. With several blocks a segment is a delay after the start of a block: the segments of a buffer are added.
- Each peak of the table is a trace.
- The TIC and BPC need every sample, so they are computed when they are asked for (`index_without_tic`).
- `method/1` has the attributes of the file. The name of the computer is marked `identity`.

## Damaged and cut files
- A buffer whose block does not read is a damaged spectrum, counted. A file cut before the names of its groups does not open.

## Checks
- `tests/tofwerk.rs` and `reader_mutations.rs` use `tests/data/hdf5/synth*.h5`, written by h5py with invented numbers (`tests/hdf5_fixtures.py`). `tests/test_lettori_parita_tofwerk.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_tofwerk.py`.
- Three public runs (one PTR-TOF, two icpTOF) against a separate reading with h5py: every intensity and every area equal, m/z within 0.06 ppm of the `MassAxis`, which has single precision.
- Not seen: a real file with more than one block, `EventList` in place of `TofData`, a calibration mode other than 0 and 2. The `.h5` of the IONICON program ioniTOF is another format and is refused.
