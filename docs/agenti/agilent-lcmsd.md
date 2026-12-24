# Agilent LC/MSD run of ChemStation

Code: `crates/mzlab-core/src/agilent/lcmsd.rs` (settings of the signals), `reader_signals.rs` (the reader), `datams.rs` (the records). Tests: `crates/mzlab-core/tests/agilent_datams.rs`, `tests/test_agilent_d.py`, `tests_e2e/e2e_agilent_gc_datams.py`.

- The instrument takes up to four signals in turn and writes a file for each, `MSD1.MS` to `MSD4.MS` («MSD Spectral File», the records of `data.ms`). They are read as `data.ms` when that is missing (`Files::data_name`).
- With more than one, each is a sample of the folder, so no trace mixes two of them: the name is `run signal 2 ESI-`, the id the number of the signal. One that does not read is named in the first and its scans are counted.
- The high byte of the record flag is the number of the signal, not the polarity.
- Polarity and ion source of a signal are in `ACQ.M/ACQ.MS`, plain text: `Signal Summary 2=ENeg` (APCI or ESI, positive or negative), else `Polarity 2=1`. In the files seen `Polarity` is only 0, positive; 1 as negative is the convention of the maker.
- The model is `InstrumentType` of `MSACQINF.REG` (UTF-16 text after its length). Without it and without `Devices.xml` the instrument is the header string at 0xD0, a name the laboratory chose, cut short.
- The UV spectra (`dad1.uv`) and the detector traces (`.ch`) beside the signals go with each of them: `agilent-detectors.md`.
