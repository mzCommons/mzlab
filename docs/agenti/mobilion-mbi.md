# MOBILion reader (`.mbi`, SLIM ion mobility)

`crates/mzlab-lettori/src/mbi/` (feature `hdf5`, in the `.wasm` module `aperti`, which has the same HDF5 reader). Registry entry `mbi`. MOBILion instruments put a SLIM ion-mobility separation before an Agilent Q-TOF. The layout below was worked out from public files: no code of another reader and no maker library is used.

## File (`frames.rs`)
- One HDF5 file. `data-description/global-description` holds the run and `data-description/frame-N-metadata` each frame, all as attributes of a group (mostly text, some of it JSON). `data-cubes/frame-N-data` holds the counts. `rt-tic` has the total of each frame.
- `hdf5/attr.rs` reads attributes kept in the object header, versions 1 to 3. `File::members` lists a group. `File::read_table` reads chunks of two dimensions: the instrument may write one column in each chunk.
- Used from the run: `adc-sample-rate`, `acq-timestamp`, `acq-ms-model`, `acq-software-version`. Used from a frame: `cal-ms-traditional`, `frm-polarity`, `frm-start-time` (s), `frm-dt-period` (ms), `frm-collision-energy`, `frm-mux-gate`, `frm-mux-sequence`.

## Points (`points.rs`)
- A scan is one step of the arrival time. It keeps only the stretches of the flight time with ions: `data-positions` has the first sample of a stretch and the one after its last, `data-counts` the counts of all stretches in a row.
- `index-positions` and `index-counts` say where each scan starts in the two. `at-tic` is the sum of the counts of a scan.
- With `t` = sample / `adc-sample-rate` in µs: `m/z = (slope · (t − intercept))² · (1 − r(t) / 10⁶)`, where `r(t)` is the polynomial `mz_residual_terms` in ppm. A sample before the time zero has no m/z and is left out.
- Drift time in ms: scan · `frm-dt-period`. A frame let in by a coded gate has none: its scans are not drift times until it is decoded.

## What is written
- One frame is one profile spectrum: the counts of its scans added sample by sample, with a zero on each side of a peak. The mzML also holds the points of the single scans with their drift time (`MS:1003007`). `tof_frames.rs` does this for `uimf` too.
- A run that alternates frames at 0 V and frames with collision energy has the second as MS2 without precursor, with their energy: every ion is fragmented. One energy in the whole run leaves every frame MS1.
- The TIC and BPC take the MS1 frames.
- `method/1` has the attributes of the run and of the first frame. JSON readings (`readbacks`) and settings (`frm-method-state`) become one field each. The name of the operator is marked `identity`.
- A frame with no calibration is counted as missing (`BRUKER_NO_CALIBRATION`).

## Damaged and cut files
- A frame whose attributes do not read is left out and counted. A scan whose counts do not add up to `at-tic` makes its frame a damaged spectrum.
- A lost attribute of the run is passed over, except the sampling rate: every m/z needs it.
- HDF5 rewrites the names of a growing group further on in the file, so a file cut before the last copy of them does not open.

## Checks
- `tests/mbi.rs` and `reader_mutations.rs` use `tests/data/hdf5/synth.mbi` and `synth_plain.mbi`, written by h5py with invented numbers (`tests/hdf5_fixtures.py`). `tests/test_lettori_parita_mbi.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_mbi.py`.
- Three public runs against a separate reading with h5py: every point, count and drift time equal.
- The masses of the tuning ions are within half a sample of their known values, in both polarities. Not compared with the maker's software.
- Not seen: a coded gate in use, a frame with more than one energy, `cal-ms-polynomial`. The calibrations of the drift time and of the cross section are not read.
