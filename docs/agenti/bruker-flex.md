# Bruker flex reader (MALDI-TOF, `fid` with `acqus`, or `.mcf` containers)

`crates/mzlab-lettori/src/brukerflex/` (feature `brukerflex`; the site has it in the module `bruker`). Registry entry `bruker-flex`: microflex, autoflex, ultraflex, rapifleX. The formulas below were worked out on public files and their references. Do not take code from `readBrukerFlexData` (GPL-3) or `readbrukermaldi` (LGPL).

## Sample
- A sample is a folder with any name: `<sample>/<spot>/<run>/[<parent>.LIFT/]1SRef/fid`. The spot is `0_B1` (chip, row, column) or `0_R00X012Y034` (a pixel). No file names the sample, so the names of the spots tell it: `flexname.rs` (core), `folder.rs` (`is_run`, for CLI and app), `BrukerFlex` in `agilent-d.js` and `flexOf` in `cartella-puntata.js` (page). Keep them alike.
- One spot, or the folder of one spectrum, opens alone.
- Files read: `fid` and `acqus` (`acqu` when there is no `acqus`). The maker's results (`pdata/`, methods) are left.
- `recognize` wants "flex" in `##SPECTROMETER/DATASYSTEM`: an NMR experiment has the same two names (`err.file.brukerFlex`), and a `fid` in a `.d` folder is an FT-ICR (`bruker.md`).
- A sample has hundreds of files and all stay open: `folder::allow_open_files` raises the limit of the process (macOS starts with 256).
- A spectrum with no parameters, or with a `fid` of another length than `TD`, is counted as lost (`SPECTRUM_DAMAGED`); a sample with none to read is `err.file.brukerDamaged`.

## Files
- `fid`: `TD` whole numbers of 32 bits, little endian (`BYTORDA` 0) or big endian (1). mzLab writes every profile point. Compare the intensity array with the integers in `fid` and the default msconvert profile. Vendor peak picking can produce an empty centroid spectrum even for a complete profile. Report that difference separately and retain the acquired points.
- `acqus`: `##$NAME= value` lines, Latin-1 (`params.rs`). The time of point `i` is `T = DELAY + i * DW`, in ns. `DELAY` is rounded to whole ns and `DW` to eight digits: the constants of the calibration in `NTBCal` start with the exact ones, which are used when they are less than 1 ns and 1 ppm away.

## m/z (`calib.rs`)
- MS: `A = ML3`, `B = sqrt(1e12 / ML1)`, `C = ML2 - T`; sqrt(m/z) solves `A x^2 + B x + C = 0`.
- Calibrator 12 (`V1.0CTOF2CalibrationConstants` in `NTBCal`): `T = t0 + B y + A y^2 + D y^3` with `y = sqrt(m/z + E)`; `D` and `E` are the two constants after `ML3`. Found from the m/z the maker's library gives (equal to the last bits of the time, on one public ultrafleXtreme spectrum); without them the m/z were off by up to 0.8%. What the number after them (2) says is not known.
- High precision (`HPClUse` yes, coefficients in `NTBCal`): `m - w * poly(m)`, with `w` = 1 inside the range and `exp(-d^2)` outside, `d` in m/z from the edge. The fade is a guess that fits: within 1 m/z below the range the only reference differs by up to 0.4 ppm.
- LIFT (`SPType` 2, `ML1..3` zero): a polynomial of sqrt(m/z) in `NTBCal` gives the time after `T0`, the second of the two times before the precursor (the first is the one of the method, 16 ns away in a real spectrum); it is solved by bisection inside its range and goes on along the tangent outside.
- An unknown calibrator or `SPType` is read with the constants of the file and carries a warning (`meta.missing`).
- A folder with only one of the two files, or with parameters that do not end with `##END=` (every real one does) or hold a byte zero (a block never written), is a damaged spectrum: counted, the others are read. A cut parameter file may have lost the calibration, so its m/z are not shown. The counts have no checksum: a `fid` overwritten in place cannot be recognised, unless its end is zeros (`Row::ends_blank`): the last 256 counts, in a row over 16 times longer than any other row of zeros in it. That spectrum stays, with the counts that arrived, and is counted as damaged.
- `libm::exp`, not the one of the system: the same bits in the site and in the app.

## Containers of flexImaging (`container.rs`, `blob.rs`)
An image acquired by flexImaging (seen: an ultrafleXtreme, flexControl 3.4, and a rapifleX, flexControl 4.0) is a `.d` folder with no `analysis.*` and no `fid`. The layout was worked out on three public CC0 images; no code of another reader was used.
- `Storage.mcf_idx` (SQLite): `DataSources.ProgramName` (a name with "flex" is ours; a rapifleX run says `acqe.exe`, its acquisition engine, and is known by the parameter `NTBCal`; anything else is `err.file.notAccepted`), `ListStreams` (container number and its GUID), `SandboxInfo.sandboxType` (1 raw data, 2 results). Q-TOF runs with `analysis.baf` have the same files for the results of DataAnalysis: they are not read. The runs of ftmsControl (FT-ICR) have a reader of their own: `bruker-mcf.md`.
- `<guid>_N.mcf_idx` (SQLite): `ContainerIndex` (GUID, kind, offset and size of each blob of `<guid>_N.mcf`; kind 259 parameters, 258 counts, 1 the rest), `SandboxMember.ObjectResType` (520: names of the parameters), `Relations` (type 4: from a calibration to its spectrum). Only the raw containers are read: 1 has the spectra, 2 their calibrations.
- Blob: `C0 DE AF FE 01`, then a value: a type byte and its content. `00` nothing, `01` object (GUID of the class, number of fields, then number and value of each), `02` list (class, count, values with their types), `03` array (one type, count, values), `1F` f64, `20` f32, `22` bytes, `25` i32, `26` u32, `27` i64, `2A` text, `2B` GUID. Counts are varints, low bits first. The number of a field is negative (-1, -2, ...) the first time, and its name follows.
- Parameters: lists of `Key` and `Value`; the declarations of blob 520 give each `Key` its `PermanentName`, the name it has in `acqus`.
- Counts: `Intensities` is the exponential Golomb code of `bruker-baf.md` with the magic `0xBCA3`: the start of a spectrum may be over 255 counts, and a rapifleX image has hundreds everywhere. `UncompressedPoints` and `MaxIntensity` (-1: not said) must match what was decoded, or the spectrum is counted as lost.
- Calibration: `Transformator` holds `TimeDelay`, `TimeBase`, `C0`..`C3` and `DM`, which are the start, the step, `ML2`, `ML1`, `ML3`, and the `D` and `E` of calibrator 12 above. The reference peaks written in the blob come back to the last bit. A spectrum with no calibration blob uses `ML1`..`ML3` and carries a warning.
- Spectrum id in the mzML: `uuid=` and the GUID (`MS:1002303`; the schema wants a name before the value).
- Not seen: LIFT spectra in a container, a program other than flexControl.

## Spectra (`listing.rs`)
- Names: `TOF MS reflector [0_B1/1/1SRef]`, `TOF MS linear [...]`, `TOF MS2 650.5000 LIFT [...]`. The brackets hold the place; the reader of the names drops them, so the spots of one kind are one group.
- The order is by the time of acquisition; the time axis is minutes from the first spectrum. The spots are not one run: a trace over them is a list of spots.
- LIFT is written as `MS:1002000`; msconvert says CID.
- A linear spectrum has steps above 0.6 m/z at high mass: `spectrum_grid.rs` (`is_flight_axis`) tells a whole flight axis (steps equal in sqrt(m/z)) from a list of peaks, so it is profile.

## Checks
- `tests/bruker_flex.rs`, unit tests and `robustness_bruker_keys.rs` run on `tests/common_flex` (a writer of samples with invented numbers); `tests/test_lettori_parita_flex.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_bruker_flex.py` (a picked folder and a `.zip`).
- Against the peak lists of the maker (`pdata/1/peaklist.xml`: `ind` is the place in the `fid`) of a reflector spectrum and two LIFT spectra: every m/z within 0.001 ppm.
- Containers: three peak lists of flexAnalysis in the results container of a public image (blobs with `PeakData`) have the peaks of three spectra: heights within a few percent, masses within about one sample, no constant shift.
- rapifleX LIFT (2 spectra, 263 peaks of the maker's lists): m/z within 0.001 ppm of `peaklist.xml`; msconvert gives the same intensities but m/z 110 to 730 ppm off. It is not the reference there.
- Against msconvert (ultraflex, 3 reflector and 2 LIFT spectra): same intensities, m/z within 0.06 ppm, the precision of its 32-bit masses. Against the mzXML of a high-precision spectrum: the same, but for the fade above. 120 linear and reflector samples from public deposits open with no reference to compare.
- Not seen: PSD (`SPType` 1), negative ions with a reference, a big-endian file, images of many thousand pixels as folders.
