# Bruker YEP reader (ion traps, `.d` with `analysis.yep`)

`crates/mzlab-lettori/src/brukeryep/` (feature `brukeryep`; the site has it in the module `bruker`). Registry entry `bruker-yep`: esquire, HCT and amaZon (PSI-MS calls the format "Bruker/Agilent YEP": a trap sold by Agilent may write it too, none was seen). No open reader of this format was found: the layout below was worked out on public files and one reference of msconvert.

## File (`blocks.rs`)
- The file starts with `Yellop`; when those bytes are overwritten the blocks are still found by their marker and the read says `warn.bruker.startDamaged`. Then a chain of blocks: marker `FA 0B DB DB`, eleven `u32` (compressed length, spare room, kind, number, two flags, five keys), zlib data. The tables that point at the blocks are not needed.
- Kinds read: `0x106` run and start date (UTC), `0x136` software and operator, `0x113` model and serial number, `0x115` instrument, `0x125` sample, `0x13B` spectra, `0x13D` the table written when the run ends. A file without that table is cut or still being written: `TRUNCATED` when numbers are missing inside, else `warn.file.cutUnknown`, as nothing says how many spectra followed.
- In a `0x13B` block the third key is the number of the spectrum, the fourth what it holds: 2010 the profile, 2000 the lines. Spectrum 0 holds the dictionary of the parameters (1010).

## Spectrum (`spectrum.rs`)
- A header of 24 `i32` (profile) or 20 (lines), then sections `u16 size, u16 group, u32 tag`. Group 8: number and value of each parameter. Group 10: how many precursors, and their m/z. The MS level is 1 + precursors.
- Profile: a grid of whole steps, `m/z = step / steps for each unit`. A positive number is the next intensity, a negative one the step of the next intensity. Of an empty stretch only the zeros beside the peaks are written, as for BAF.
- The profile is written when there is one, else the lines, as msconvert does.
- The totals come from the points: with the rolling average on, the sum and base peak of the header are of the spectrum before the average.

## Parameters (`params.rs`)
- The numbers of the parameters change with the version of the instrument software, their names do not: always look one up by name (`iIonNeg`, `rScanBegin`, `rMassAto2`).
- The isolation is `rMassAto{stage}` when the instrument chose the ion, `rIsolMass{stage}{ion}R` when the method did. Width and charge come from the matching parameters.
- The filter of a scan whose ion the instrument chose says `d`, as a Thermo filter does (`ITMS d MS2 ..`), so a sparse list of picked ions is read as DDA and not as PRM.
- The dissociation is written as CID, except for an ion that was isolated and not fragmented, and for a run with the source of reagent ions on (`iEtdSourceOn`): the file is not known to say which spectra are ETD.
- The serial number tells the series: `HCTrf` is an amaZon, `HCT` an HCT, `esquire` an esquire.

## Checks
- A data file kept alone (`S1.yep`, `S1.baf`) is the run `S1.d` to the page: the app takes it from the command line and the file dialog (`mzlab_lettori::is_lone_bruker`), and Flow and the last session read the file itself (`conv_queue::lone_bruker`).
- `tests/bruker_yep.rs` and `robustness_bruker_keys.rs` run on `tests/common_yep` (a writer of runs with invented numbers); `tests/test_lettori_parita_yep.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_bruker_yep.py`.
- Against msconvert (HCT ultra, MS and MS2): every spectrum has the same points, intensities, times and precursors; m/z within 0.05 ppm, the precision of its 32-bit masses.
- Eight runs from public deposits (HCT in negative mode, amaZon with changing polarity, amaZon ETD) open whole, with no reference to compare.
- Not seen: MS3, spectra known to be ETD, a run of lines alone, an esquire.
