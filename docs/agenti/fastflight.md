# JEOL AccuTOF with a FastFlight digitizer (`MsData.FFC` with `MsData.FFT`)

`crates/mzlab-lettori/src/fastflight/` (feature `misc`, `.wasm` module `misc`, registry entry `jeol-fastflight`). A run is a folder. The layout comes from two public files and from pyccutof (Adam Birdsall, MIT), a Python program that describes it; no code of it is copied.

## The files
- `.FFC` (index) leads, `.FFT` (spectra) is needed: without it `err.file.fastflightSet`. `pair.rs` finds the others for the CLI and the app, `imzml-pair.js` for the page. The Access tables (`AcquisitionData.7dd`, with the mass range) and the analog traces (`Analog1.7an`) are not read: no public file.
- Every run has the same file names, so the sample takes the name of the folder where the reader is given it. The CLI numbers outputs with the same name.

## Index (`.FFC`)
An i32 that is not the number of spectra held, then records of 36 bytes, little endian: protocol i32, time i32, length i32, total i64, offset i64, multiplier 8 bytes.
- The length of the first record is too long: a spectrum ends at its last frame, never by this number.
- The time counts ticks of 2.5 ms when the multiplier is zero. pyccutof notes 5 ms for a computer without the signal processor of the digitizer: the run does not say which, so such a run would have half its times. Another multiplier was never seen: its unit is unknown, so those spectra have no time.
- The total is what the digitizer computed above its background. It is the total of the scan in mzLab.

## Spectra (`.FFT`)
A head with the protocols, then 24-bit little-endian words in frames (`frames.rs`):
- `FFFFFF`, then `FFxxxx`: the low 14 bits are the length of the frame in words, `4000` marks the first frame and `8000` the last.
- The first frame has the clock as its next word. `FF8000` comes before the number of a channel. `FFxxxx` below it starts the values, `xxxx` channels after that one: a compressed spectrum has many, with the channels between left out.
- Channel 0 repeats the clock. After the last channel comes the total, low word and high word.
- The digitizer adds a constant to each channel. The reader subtracts the median of the spectrum and sets what is below it to zero; the scan header has the constant. With it, isotope ratios would be wrong. A compressed spectrum keeps its values: it has only the peaks, and its median is not the constant.

## Masses
The run holds no calibration that is known. Without one the spectra are left out and counted (`warn.file.noCalibration`), and only the total and the highest point are read. The user writes `MsData.mzcal` beside the data (`calibration.rs`):
- a line `channel m/z` for each known peak, two at least: least squares on √(m/z) = a + b · channel; or
- one line `polynomial` with the coefficients from the highest power down, for a curve made in another program. Channels count from the clock, which is 0.

The Method view and `method/1` list the channels of the ten strongest peaks. A text that makes no growing curve is `err.file.fastflightCalibration`.

## Damage
- An index cut short: the other spectra are found in the `.FFT`, with their time from the clock.
- A cut or damaged frame: the spectrum keeps the channels read and counts as partial.

## Checks
- `tests/fastflight.rs` and the fuzz target `lettori_fastflight` use `tests/common_fastflight`, with invented numbers. `tests/test_lettori_parita_fastflight.py`: the module and the CLI write the same mzML. Browser: `tests_e2e/e2e_fastflight.py`.
- Two public files: all channels, times and totals equal those of pyccutof (its `readffc` does not run on NumPy 2: the index was read with its record type). Calibrated on two known ions, the isotope peaks fall where they should.
- Not seen: a whole run folder, a compressed spectrum (tested on invented numbers), more than one protocol, the `.jmc` text.
