# IONTOF reader (`.itm`, `.ita`, `.itmx`, `.itax`)

`crates/mzlab-lettori/src/iontof/` (feature `iontof`, in the `.wasm` module `misc`). Registry entry `iontof`. The files come from the secondary ion mass spectrometers of IONTOF (TOF.SIMS, and the hybrid with an Orbitrap) and their program SurfaceLab. The layout was worked out from public files and from the free library pySPM (Apache-2.0): no code of another reader and no maker library is used.

## File (`tree.rs`, `props.rs`)
- `ITStrF01`, then a tree of blocks. A block is one byte of kind, six `u32` (25, length of the name, id, children, length of the value twice), the name and the value. Kind 1 is a folder, 3 the block where a folder goes on, 0 a value, 0x80 a value packed with zlib, 4 a long value that is not packed.
- A folder block has the place of its next block at 33 and rows of 33 bytes from 41: kind, place and length of the name, id, flag, length, place of the child.
- The settings (`propstart`, `propend`, `Header`, `properties`) have a name in UTF-16, a whole number, a real number and the text SurfaceLab shows.
- What a file holds decides how it is read, not its name (`find.rs`): `rawdata` is an `.itm`, `filterdata` an `.ita`, `CommonDataObjects/SIMSDataSet` an `.itmx`, `CommonDataObjects/DataViewCollection` an `.itax`.

## Time of flight
- m/z = ((channel - k0) / sf)², in channels of 50 ps. `channelwidth` gives the width of a bin: 100 ps in the analyses, two channels.
- `.itm`: `rawdata` is a list of marks. `6` starts a scan, `18` is its time in ns, `14` a packed list of words. A word starting with C0 is the column, with D0 the row, with 40 the pixel; the others are ions, by channel. The last scan can be empty: it was starting when the run ended, and it is left out.
- The primary ions reach one side of the image later than the other. SurfaceLab takes the delay away before it adds the columns. `columns` does the same: `c · (x - (n - 1) / 2)` rounded to a channel, where `c` is the width of a pixel over the speed of the primary ions, over the width of a channel, times √½. The shift of the first and the last column is in the header of each scan. When a setting is missing there is no shift.
- `.ita`: `ScanSpectra` has the counts of each scan by bin. Versions without it have only the total `Data`. The mass scale is the one next to the spectrum, because the analyst can calibrate again.
- `.itmx`: `MacroChannelInfo` lists blocks of 256 bins of `SIMSData`: place, size, number of scans. A block starts with the scans it has and where they begin. Then a word for each bin (8 bits of bin, 24 of number of ions less one) and two bytes for each ion, column and row.
- `.itax`: the total spectrum of each data view.

## Orbitrap
- `.itm`: mark `64`, one for each spectrum: 20 bytes, then the masses and the intensities in double precision. The mark `62` before it has the column, the row, the scan, the number of the spectrum and, as the seventh word, its shots. The spectra are written in groups, each after the clock of its end (mark `18`): the time of a spectrum is counted back from there, by its shots and those after it times the cycle time.
- `.itmx`: `RawData-massValues` and `RawData-intensityValues`, cut by `RawData-pixelOffsets`. m/z = sf / (k0 - channel)². The two files of one run differ by 0.2 ppm and by some points at the sides of the peaks; the totals are equal.
- Image: one spectrum for each pixel of each scan, in the order scan, row, column (`sizeZ`, `sizeY`, `sizeX`; checked pixel by pixel against the raw run). The pixel is in the header of the scan and in the mzML as `IMS:1000050 position x` and `IMS:1000051 position y`, from 1, the names the image of an ion looks for (`ion-image.md`). With `injectionsPerVoxel` above 1 no pixel is written.
- A run with both analysers is two samples, `TOF` and `Orbitrap`. The `.itm` has the marks `14` and `64` together. The `.itmx` has the second analyser in `CommonDataObjects/AdditionalDatasets/{GUID}`, a data set like the first.
- MS level, isolation and energy come from `Acquisition.#n`, where n is the phase with the Orbitrap (`subphaseIndex` counts from 0). When more than one phase has it and the file does not say which, the level is 0 (not said).
- An `.itax` of the Orbitrap has no spectra and says so (`err.file.iontofNoSpectra`).

## What is written
- One scan over the surface is one profile spectrum: raw counts, not corrected for the dead time.
- Times are minutes from the start of the run in the `.itm`. In the `.ita` and `.itmx` they are the shots of the scans before, by the cycle time: without the pauses. In an `.itmx` with both analysers, each scan has the shots of the first and then those of the second.
- `method/1` has the settings of the start and of the end. Names of files and paths are marked `identity`.

## Damaged and cut files
- A scan whose list does not unpack is a damaged spectrum, counted. A folder that breaks off keeps the children before the break. An `.itm` cut at a third or at two thirds gives the scans before the cut.

## Checks
- `tests/iontof.rs`, `reader_mutations.rs` and the fuzz target `lettori_iontof` use the writer `tests/common_iontof/mod.rs` (invented numbers). `tests/test_lettori_parita_iontof.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_iontof.py`.
- Ten public files. Two runs exist as `.itm`, `.ita` and `.itmx`: every bin of every scan is equal between `.ita` and `.itmx`, and the ions are as many in all three. Between the raw run and the analysis 0.4 to 2 % of the ions fall in the bin next door: SurfaceLab also takes away a smaller tilt between the rows, which is not decoded.
- Not seen: images of more than 256 columns or rows in an `.itmx` (four bytes for each ion are assumed), stage scans of many fields, files older than SurfaceLab 6.
