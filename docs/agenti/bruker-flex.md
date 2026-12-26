# Bruker flex reader (MALDI-TOF, `fid` with `acqus`)

`crates/mzlab-lettori/src/brukerflex/` (feature `brukerflex`; the site has it in the module `bruker`). Registry entry `bruker-flex`: microflex, autoflex, ultraflex, rapifleX. The formulas below were worked out on public files and their references. Do not take code from `readBrukerFlexData` (GPL-3) or `readbrukermaldi` (LGPL).

## Sample
- A sample is a folder with any name: `<sample>/<spot>/<run>/[<parent>.LIFT/]1SRef/fid`. The spot is `0_B1` (chip, row, column) or `0_R00X012Y034` (a pixel). No file names the sample, so the names of the spots tell it: `flexname.rs` (core), `folder.rs` (`is_run`, for CLI and app), `BrukerFlex` in `agilent-d.js` and `flexOf` in `cartella-puntata.js` (page). Keep them alike.
- One spot, or the folder of one spectrum, opens alone.
- Files read: `fid` and `acqus` (`acqu` when there is no `acqus`). The maker's results (`pdata/`, methods) are left.
- `recognize` wants "flex" in `##SPECTROMETER/DATASYSTEM`: an NMR experiment has the same two names (`err.file.brukerFlex`), and a `fid` in a `.d` folder is an FT-ICR (`bruker.md`).
- A sample has hundreds of files and all stay open: `folder::allow_open_files` raises the limit of the process (macOS starts with 256).
- A spectrum with no parameters, or with a `fid` of another length than `TD`, is counted as lost (`SPECTRUM_DAMAGED`); a sample with none to read is `err.file.brukerDamaged`.

## Files
- `fid`: `TD` whole numbers of 32 bits, little endian (`BYTORDA` 0) or big endian (1). Every point is written, as msconvert does.
- `acqus`: `##$NAME= value` lines, Latin-1 (`params.rs`). The time of point `i` is `T = DELAY + i * DW`, in ns. `DELAY` is rounded to whole ns and `DW` to eight digits: the constants of the calibration in `NTBCal` start with the exact ones, which are used when they are less than 1 ns and 1 ppm away.

## m/z (`calib.rs`)
- MS: `A = ML3`, `B = sqrt(1e12 / ML1)`, `C = ML2 - T`; sqrt(m/z) solves `A x^2 + B x + C = 0`.
- Calibrator 12 (`V1.0CTOF2CalibrationConstants` in `NTBCal`): `T = t0 + B y + A y^2 + D y^3` with `y = sqrt(m/z + E)`; `D` and `E` are the two constants after `ML3`. Found from the m/z the maker's library gives (equal to the last bits of the time, on one public ultrafleXtreme spectrum); without them the m/z were off by up to 0.8%. What the number after them (2) says is not known.
- High precision (`HPClUse` yes, coefficients in `NTBCal`): `m - w * poly(m)`, with `w` = 1 inside the range and `exp(-d^2)` outside, `d` in m/z from the edge. The fade is a guess that fits: within 1 m/z below the range the only reference differs by up to 0.4 ppm.
- LIFT (`SPType` 2, `ML1..3` zero): a polynomial of sqrt(m/z) in `NTBCal` gives the time after `T0`, the second of the two times before the precursor (the first is the one of the method, 16 ns away in a real spectrum); it is solved by bisection inside its range and goes on along the tangent outside.
- An unknown calibrator or `SPType` is read with the constants of the file and carries a warning (`meta.missing`).
- A folder with only one of the two files, or with parameters that do not end with `##END=` (every real one does) or hold a byte zero (a block never written), is a damaged spectrum: counted, the others are read. A cut parameter file may have lost the calibration, so its m/z are not shown. The counts have no checksum: a `fid` overwritten in place cannot be recognised.
- `libm::exp`, not the one of the system: the same bits in the site and in the app.

## Spectra (`listing.rs`)
- Names: `TOF MS reflector [0_B1/1/1SRef]`, `TOF MS linear [...]`, `TOF MS2 650.5000 LIFT [...]`. The brackets hold the place; the reader of the names drops them, so the spots of one kind are one group.
- The order is by the time of acquisition; the time axis is minutes from the first spectrum. The spots are not one run: a trace over them is a list of spots.
- LIFT is written as `MS:1002000`; msconvert says CID.
- A linear spectrum has steps above 0.6 m/z at high mass: `spectrum_grid.rs` (`is_flight_axis`) tells a whole flight axis (steps equal in sqrt(m/z)) from a list of peaks, so it is profile.

## Checks
- `tests/bruker_flex.rs`, unit tests and `robustness_bruker_keys.rs` run on `tests/common_flex` (a writer of samples with invented numbers); `tests/test_lettori_parita_flex.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_bruker_flex.py` (a picked folder and a `.zip`).
- Against the peak lists of the maker (`pdata/1/peaklist.xml`: `ind` is the place in the `fid`) of a reflector spectrum and two LIFT spectra: every m/z within 0.001 ppm.
- Against msconvert (ultraflex, 3 reflector and 2 LIFT spectra): same intensities, m/z within 0.06 ppm, the precision of its 32-bit masses. Against the mzXML of a high-precision spectrum: the same, but for the fade above. 120 linear and reflector samples from public deposits open with no reference to compare.
- Not seen: PSD (`SPType` 1), negative ions with a reference, a big-endian file, images of many thousand pixels.
