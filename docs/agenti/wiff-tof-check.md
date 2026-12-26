# SCIEX TOF `.wiff`: what is read, what is checked, what is left

Checked on the public TripleTOF, X500 and ZenoTOF files of the data repository and of the reference library (`tools/library.py`). Method of the coverage table: `reader-coverage.md`. Format facts of the `.wiff` and its TDC blocks: `wiff-full-spec.md` §4. The code is `wiff/tof.rs` (m/z of a block), `wiff/dad.rs` (`decode_tof_block`, `tof_bin_step`, `TofSampleData`) and the scan types 8 and 9 of `wiff/modes.rs`.

## Result
| Instrument | Files tried | Result |
|---|---|---|
| TripleTOF 5600 SWATH, TOF MS and TOF MS/MS | 1 | read; all 1,691 spectra of msconvert are ours, point for point |
| TripleTOF 5600 IDA | 1 | read; precursors from `DDERealTimeData`; no msconvert file |
| TripleTOF 6600 SWATH | 1 | read; no msconvert file |
| ZenoTOF 7600 TOF-MS | 1 | read; all 468 spectra of msconvert are ours |
| ZenoTOF 7600 DDA (library) | 1 | read; 39,954 spectra, the same count as msconvert; first 2,000 compared: level, time, points, precursor, collision energy, charge |
| ZenoTOF 7600 MRM-HR (library) | 1 | MS1 and the points of MS/MS equal msconvert; the precursor of MS/MS is left out (see follow-ups) |
| ZenoTOF 7600 SWATH | 1 | read; the deposit lacks two blocks (`warn.file.truncated`) |
| QSTAR Elite IDA (Analyst QS 2.0, public deposit) | 1 | read, both samples; no msconvert file |
| QSTAR XL IDA of 2005 and 2006, spectra inside the `.wiff`, 256-byte headers | 3 | read; all 9,184 spectra of msconvert are ours (541 of them MS/MS): same points and counts, m/z equal in every bit |
| QSTAR Pulsar TOF MS, spectra inside the `.wiff` | 1 | read; every spectrum of msconvert is ours: same points and counts, m/z equal in every bit |
| X500 QTOF, ZenoTOF DDA and EAD deposits, another QStar Pulsar (no `.wiff.scan` in the deposit) | 4 | `err.file.wiffNeeds2` for X500 and ZenoTOF (the spectra are in the `.wiff2`, an encrypted container, `LEGAL.md`: never read, no protection is circumvented; the user exports mzML with SCIEX OS), `err.file.wiffNoScan` for QStar at the time of this check; since #8767 it opens with its total trace |

`tests/wiff_tof_reference.rs` keeps the two runs with an msconvert mzML in the data repository as a test (every spectrum: id, level, time, polarity, non-zero points, m/z within 1e-9, counts).

## What the format says
1. **Blocks.** A scan with code 8 or 9 is a `0xffffffff` TDC block (`wiff-full-spec.md` §4.5). The bytecode gives the same non-zero points and counts as msconvert, and the same number of non-empty scans (one per `Idx` row with a size).
2. **m/z.** With `dt` = `TDCInfo` +32, the time of point `k` of a block (empty bins counted) is `dt * (first_bin + step * k)`, then `m/z = ((t - t0) * a)^2`, with `a` and `t0` of the scan in `TOFCalibrationData` (row `cycle * experiments + experiment`; fit residual 1e-14). A QSTAR keeps no row per scan (the count at +52 is 0): every scan is read with the calibration of the run, `a` at +32 and `t0` at +40 (`TofSampleData::calibration_of`). With rows, the calibration of the run never stands in for a missing one.
   In the oldest files (256-byte headers, `wiff-full-spec.md` §4.6) the time of point `k` is `dt * (k + 1)`, whatever the `step`. Until 26 Dec 2026 it was read as `dt * step * k`: one tick early, and twice as long where the step is 2. The precursors the instrument picked from its own surveys say the same as msconvert: with `k + 1` they fall within half a tick of the centroid of the peak.
3. **`step` is the u32 at +56 of `ExperimentHeaderEx`** of each experiment: 4 (TripleTOF MS1), 8 (TripleTOF 5600 MS/MS), 6 (ZenoTOF DDA), 80 (ZenoTOF TOF-MS), 12 and 40 (QSTAR MS1 and MS/MS), 4 on the other runs.
4. **Calibration rows of scans never acquired are junk** (zero, NaN or tiny numbers): the row must stay in its place, or every later scan gets the calibration of its neighbour. A scan whose calibration is not finite is left out and counted, never read with a guess.
5. **Empty scans.** A row with size 0 is a cycle with no ion: no spectrum, as msconvert. The unfinished last cycle of a run is left out by msconvert (the vendor library counts whole cycles); mzLab keeps its scans, which are real (TripleTOF 5600 SWATH: 30 more spectra, all of the last cycle).
6. **Profile points.** msconvert writes a zero-count neighbour next to some points; mzLab writes only the points that hold counts (`profile` flag, as for the 3200 QTRAP). Intensities are the ion counts.
7. **Precursor.** On an IDA or DDA run it is the survey's pick in `DDERealTimeData` (slot `cycle * (experiments - 1) + experiment - 1`), equal to msconvert. The mass in `ExperimentHeader` of a TOF MS/MS experiment is not the isolated m/z in general (SWATH: 453.02 against the window centre 457.5; DDA: a placeholder), so it is never used. The collision energy comes from the method (equal to msconvert on the ZenoTOF DDA run).
8. **TIC and BPC.** All the TOF experiments of a sample share one `TIC` and one `BPC`, one point for every `Idx` row, a zero for the cycles that hold no ion (772 points for 468 spectra). A row of size 0 is never "cut" by a short `.wiff.scan`, wherever its offset falls: it has no block to lose. TIC = index TIC of the row, BPC = largest count of the scan; both equal msconvert on the two runs of `tests/wiff_tof_reference.rs`, and the converted mzML of the ZenoTOF run has the same times and values.
9. **Instrument.** The header lists ESI, quadrupole, quadrupole, time-of-flight, electron multiplier as msconvert does; the ZenoTOF 7600 and 7600+ have their CV term.
10. **SWATH windows.** A SWATH run keeps its windows in `MethodSubtree/Method{m}/DeviceMethod0/SWATHMethod`: a u16 count at +38, then from +40 one 20-byte entry per window (lower f64, upper f64, an f32 of 5.0). The window k belongs to the k-th TOF MS/MS experiment, when the method lists exactly one window for each; the selected ion is the centre and the offset half the width (equal to msconvert on all 37 experiments of the 5600 run, collision energy included; the 6600 and ZenoTOF SWATH runs read the same way). The stream is empty in every DDA, IDA and MRM-HR method.
11. **Targeted MRM-HR.** A TOF MS/MS experiment with no SWATH window takes the mass of its `ExperimentHeader` (f64 at +42) as the selected ion, unless all the TOF MS/MS experiments have the same one (a method may take one precursor in several experiments). MRM-HR: 100 of 100 experiments equal msconvert, collision energy included. Equal masses are a placeholder (IDA, DDA: the same mass in every experiment): the survey's pick is used.
12. **Isolation window without a method window.** Such a scan (MRM-HR, DDA, IDA) has the window of its Q1 resolution, the u16 at +58 of `ExperimentHeader`
    (`experiments::half_width`): low (0) ±1.0, unit (1) ±0.5, high (2) ±0.25, open (3) ±2.0, any other code no window. `method/1` and `file_method/1` name it in `q1_resolution` where Q1 selects ions (`methodinfo/q1.rs`). Low and unit are in real runs and equal
    msconvert: a TripleTOF 5600 IDA and a ZenoTOF MRM-HR at low, a ZenoTOF DDA and another MRM-HR at unit. High, open and the unknown code come from msconvert
    run on copies of the 5600 run and of a 4000 QTRAP run with that code changed. The width is a convention of the vendor library, not a measured one. On a
    QTRAP the unit window stays ±0.35 (`wiff-variants.md`).
13. **Device traces.** The pressure and flow traces of a TOF run are written like those of any `.wiff` (`wiff/devices.rs`). The f64 of a channel header is the sampling rate in Hz (`2.0` = one point every 0.5 s): the times of the 5600 run equal msconvert's, and a trace ends with the acquisition. Reading it as an interval in seconds made every trace four times too long.

14. **Activation.** Every MS/MS scan says beam-type CID (`MS:1000422`), as msconvert does: `wiff/modes.rs` `beam_type`, also for the QTRAP product-ion, EPI, neutral-loss and precursor-ion scans (msconvert writes no activation on the last one). MRM transitions stay plain CID (`MS:1000133`), as msconvert writes them, and so does an MS3, whose last ion breaks in the trap (no reference file). Electron-activated (EAD) scans of a ZenoTOF: no public file with its `.wiff.scan`, so nothing in the method is known to tell them apart.

## Not done
- **Coverage table.** The SCIEX rows of `docs/reader-coverage.md` come from a sweep of every `.wiff` of the data repository (`--only wiff`, 21 Dec 2026); the rows of the other formats are those of the last full sweep. A full sweep (`tools/reader_coverage.py sweep`, then `table --write`) needs the big files of the reference library and still has to be run on the owner machine or in a workflow.
- **Header checks that differ from msconvert.** TripleTOF 5600 SWATH is the one TOF run with a reference mzML; its data checks are all equal (level, time, points, m/z, intensity, window, selected ion, collision energy). Differing:
  - `count` and `paired`: mzLab keeps the 30 scans of the unfinished last cycle (point 5).
  - `scan_terms`: no longer differs. Every scan has the number of its experiment as `MS:1000616`, as msconvert writes it (`SpectrumExtra::preset`). The `analyst scan type` userParam is a choice of mzLab and no check counts it.
  - The ZenoTOF TOF-MS run differed in `scan_terms` only. The TripleTOF 5600 IDA, 6600 SWATH and ZenoTOF SWATH files have no msconvert mzML in the data repository: proof `none`.
- **Real parity.** The site and the app run the same Rust code; a byte-for-byte parity run on a real TOF file needs the library in CI.

The `.wiff2` is not a follow-up: its bytes look random (8.0 bits per byte) and `LEGAL.md` rules out reading encrypted formats. Rebuild only from the open format of the `.wiff` and `.wiff.scan` and from public files.
