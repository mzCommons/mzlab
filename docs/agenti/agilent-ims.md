# Agilent ion-mobility runs (6560, `IMSFrame.bin`)

`crates/mzlab-core/src/agilent/ims.rs` (with `ims_row.rs`, `ims_block.rs` and `reader_ims.rs`), part of the `agilent` module: header, calibration and side files are those of a Q-TOF run (`agilent.md`). The engine alone refuses such a run (`err.file.agilentIms`) and the page hands the folder to the module.

## What is shown
- A frame is one spectrum: its points added over the drift time. The list, the traces and the figures work on that.
- In the mzML each point keeps the drift time of its bin (`SpectrumExtra::frame`, array `MS:1003007` in ms, the term msconvert writes). The points of equal m/z add up to the spectrum on screen. A frame whose bins do not decode is written as its sum and counted among the losses.
- `mzml::mobility_of_array` takes the kind of that generic term from its unit.

## Files
- `MSScan.bin`: one record per drift bin of every frame, laid out as `MSScan.xsd` says; the offset of the first is the `i32` at 88. It grows to hundreds of MB, so it is read in pieces and only the place of each frame is kept.
- `IMSFrame.bin`: one record per frame (`IMSFrame.xsd`); the offset of the first is the `i32` at 72. Time, `FragClass` (2 = fragments, MS level 2), isolation window and energy.
- `IMSFrameMeth.xml`: the methods of the frames: `FrameDtPeriod` (ms of a bin), polarity, gate.
- `MSProfile.bin`: a block per bin: `f64` time of the first point, `f64` step (ns), `u32` with the points in the low 24 bits and `0x90` in the high byte, then the run-length stream of `lcprofile.rs`. A block of 20 bytes is empty.
- `MSPeak.bin` holds the peaks of the maker's feature search: not read, and named so. The copies `MSScan[1].bin`, `MSMassCal[2].bin`, … are from before each new calibration and are passed over.

## Rules
- `DriftBin` 0 is the stored sum of the frame. It is used when its ion current is that of the bins. A few frames of a real run have some counts in the sum that no bin has: those are added from the bins, so the screen and the mzML agree.
- Drift time = (`DriftBin` - 1) * `FrameDtPeriod`.
- All Ions frames: `FragClass` 2, no `IsolationMz`, and a method that selects no ion (`FragOpMode` 4, or 8 for high and low in turn). Their window is the range of the method, `MinMsBin`..`MaxMsBin` times `FrameMsXPeriod` through the run calibration, as msconvert writes it. A selective method (2) gets no window.
- All frames take one calibration, the mean of the records of `MSMassCal.bin` (`Calibration::average`), as msconvert does. With the record of each frame the masses differ by some ppm.
- `MassCalOffset` of a frame is the byte where its record starts (0: it has none, and the run may have no `MSMassCal.bin`). Records lost to a cut or to zeros stay out of the mean and the read is partial for `warn.agilent.massCal` (`mobility::calibrate`); with none left each frame is `err.file.agilentCalibration`.
- A multiplexed gate that nothing has taken apart (`ImsGateMode` 2, `ImsMuxProcessing` 1): a bin is not a drift time, so the spectra are written without it and `meta.notDecoded` says so.

## CCS
`AcqData/OverrideImsCal.xml` holds the single-field calibration of the run, when one was made (`ims_ccs.rs`): the drift gas with its mass, `TFix` and `Beta`, with `t = TFix + Beta CCS sqrt(m_ion / (m_ion + m_gas)) / z` (`t` in ms, `m_ion` = m/z times z).
- It goes with the points as the curve of `ccs::Curve` (`coefficient` = sqrt(28.0134) / `Beta`, `exponent` 1, `t0` = -`TFix`): mobilogram, feature table rows, app, site and CLI, as a Waters run (`mobility-map.md`). An mzML converted from the folder has drift times and no CCS.
- Nitrogen only. A cut file, another gas than the frame methods name, or a `Beta` that is not positive: no CCS, and `meta.notDecoded` says why.
- Checked: on two public calibrant runs the CCS of the calibrant ions agrees with their published nitrogen values within 0.5 %.

## Damaged and cut copies
- The files repeat their totals: `TIC` of a record is the sum of the counts in its block, and `FrameTic` of `IMSFrame.bin` is the sum of the bins of the frame. Both hold exactly in every run as acquired, and they are the only sign of a cut or overwritten file. The PNNL PreProcessor drops the weak points and rewrites the bins and the stored sum (drift bin 0) but leaves `FrameTic` as it was.
- `FrameTic` and the stored sum that both differ from the bins, or a block past the end of `MSProfile.bin`: the frame is counted as missing. A block with other counts: `err.file.agilent` for its spectrum.
- `Place::blank`: a bin with a `TIC` and no block, or a frame with `NumTransients` 0 where others have it, ends blank. The frame stays, with what is left of it, and is counted in `warn.agilent.damaged`. Neither happens in a whole run.

## Checks
- `crates/mzlab-lettori/tests/agilent_ims.rs` and `robustness_agilent_ims.rs` on `tests/common_ims` (a writer of frames with invented numbers). `tests/test_lettori_parita_ims.py` compares module and CLI byte for byte. Browser: `tests_e2e/e2e_agilent_ims.py`.
- Against msconvert: the three ion-mobility runs of the ProteoWizard tests, every point with the same intensity and drift time, m/z within 0.06 ppm (its 32-bit masses). 60 frames of a public run of a real instrument against its combined mzML: the same, m/z within 0.001 ppm.
- Not seen: a multiplexed run, more than one calibration in a run, frames without the stored sum. `FragEnergySegments` (an energy ramp) is kept in the metadata; no collision energy is written for it.
