# Readers of rare instruments (atom probe, MIBIscope, Hyperion, NanoSIMS, Quadstar, SHRIMP, Nu Instruments, Advion, TRIFT)

`crates/mzlab-lettori/src/rare/` (feature `rare`, in the `.wasm` module `misc`). Each file finds the runs of one format and decodes their spectra. `plain.rs` is the `Reader` of all of them: a reader gives a list of `Part` (one for each sample) and its `Points`. A new small format goes here, of one file or of a folder (`PlainReader::folder`). The layouts were worked out from public files and from the free programs named below: no code of theirs and no maker library is used.

| Entry | Files | Instrument | A spectrum is | Layout learned from |
|---|---|---|---|---|
| `leap-rhit` | `.RHIT` | atom probes (CAMECA LEAP) | the mass spectrum of the run, one | the ROOT file format (CERN); `uproot` as a check |
| `atomprobe` | `.epos`, `.pos` | atom probes (CAMECA LEAP) | the ions in groups: bins of 0.01 m/z | the published record |
| `mibi` | `.bin` that starts with `ADQ V2` | IonPath MIBIscope | a row of the image | mibi-bin-tools |
| `imc-mcd` | `.mcd` | Hyperion, imaging mass cytometry | a pixel, one point for each channel | readimc |
| `cameca` | `.im` | CAMECA NanoSIMS | a plane, one point for each mass: the sum of its image | sims |
| `quadstar` | `.sac` | Pfeiffer (Balzers, Inficon) Quadstar | a range of masses of a cycle | yadg |
| `agilent-icp` | `.icp`, alone or in its `.d` | Agilent 7500 and older ICP-MS | a sweep of a scan; a run in time is a trace for each mass (`agilent-icp.md`) | public runs and their CSV |
| `nu-tof` | a folder with `integrated.index` | Nu Instruments ICP-TOF (Vitesse) | the areas of the peaks of some acquisitions | SPCal |
| `shrimp` | `.op`, `.xml` with `<prawn_file` | SHRIMP ion microprobes | none: a sample for each spot, a trace for each mass and for its beam | Squid |
| `advion-datx` | `.datx` | Advion expression CMS, a small quadrupole for LC and TLC | a scan, profile | worked out here from public runs |
| `trift` | `.raw` that starts with `SOFH` | ULVAC-PHI TRIFT with WinCadence (TOF-SIMS) | a pass of the beam over the surface: its ions in bins of flight time | a public file and the spectrum published with it |

## Records
- `.RHIT` is a ROOT file (`rare/root.rs`: keys, deflated objects). The spectrum is its histogram `pMass`, which the program of the instrument fills after its corrections for voltage and flight path. The single hits are in the tree `nth`, but the classes with the corrections (`CBowl`, `CVoltage`, `CCalibMass`) have no public description, so no m/z is computed from them. A file that was never closed is read record after record; one cut before `pMass` is refused.
- Atom probe: big-endian `f32`, 4 (`.pos`) or 11 (`.epos`) for each ion; the fourth is m/z. An ion with mass 0 is in no spectrum. A spectrum has 10,000 ions, or a hundredth of a long run. No time and no charge are in the file.
- MIBIscope: `ADQ V2`, six `u16` (rows, columns, triggers, frames, one unknown, length of the settings), the settings as JSON, a `u64` for each pixel with the place of its data. An extraction has 8 bytes (the last `u16` is the number of pulses) and 5 for each pulse: `u16` bin, width, height. A pulse counts one. √(m/z) = (bin · 0.5 ns - offset) / gain.
- Hyperion: the data, then the description in XML as UTF-16, written again after each change: the last one counts. A pixel is `f32` for X, Y, Z and each channel, in the order of `OrderNumber`. The mass is in the name of the channel. Some versions list a region twice.
- CAMECA: the header has its size at 8 and the masses at 408 (192 bytes each, after a table of 10 places, 60 since release 4108). Its last 84 bytes are the size of the image. The byte order is the one in which the size makes sense. The pixels are not written, only their sum.
- Quadstar: 0xc8 bytes, then 9 for each block of a cycle: kind, place of its description, place of its values in the first cycle. Kind 0x11 is a range. Its values start with a `u32`, an `i16` that is the exponent of the full scale, then `f32`. A value above the full scale is written as the highest number and is left out.
- SHRIMP `.op`: lines that end with a return, as listed in `op()`. It has no masses, so the traces are numbered. The `.xml` has them.
- Nu Instruments: `run.info` is the settings in JSON, `integrated.index` the number of the first spectrum of each `N.integ`. A spectrum has four `u32` (cycle, segment, acquisition, number of peaks), then 13 bytes for each peak: `f32` time in samples of 0.5 ns, `f32` area, five zeros. √(m/z) = c0 + c1 · (time + delay of the segment). The minutes are the acquisitions done, by their period. The newer programs pack an `.integ` with gzip under the same name. The `1.raw` beside it holds raw samples: it is no Thermo file. An image has a folder for each line of the laser: each is a run.
- TRIFT: a head of lines `Key: value`, from `SOFH` to `EOFH`, filled to `HeaderSize`. Then blocks, little-endian: `u16` kind (1 ions, 2 and 3 the end and the start of a pass, 0 the last; only kind 1 has a content), `u32` milliseconds since the start when the block was written, six bytes that say nothing, `u32` length of the ions.
  - An ion has two `u32`: its flight time in picoseconds with bit 31 set, and the point of the surface (bits 0 to 7 and 11 to 18). Bit 30 of the second word means that a new pass starts.
  - √(m/z) = `Mass/Time` · microseconds + `MassOffset`; a bin is `SpecBinSize`. An ion before the start of the scale has no m/z: it is left out. The header of every spectrum says how many there are, and whether the file calls its scale not calibrated.
  - The time of a pass is the one of the block before it, so it can be early by one block.
  - Only `FileType` RDSSM with `RawFileFormatVersion` 3.0 was seen: any other is refused with its number. The points are not given: which way the image lies is not proven.

## `.datx` of the Advion expression CMS (`advion.rs`, `advion_scan.rs`)
A zip: `.scans` (XML: points of a scan, date, versions, then time in seconds, place, size and total of each scan), `.masses` (`f32`, one axis for the run), `.spectra`, `.ion`, `.tune`, `.method` and `.meta` (XML: which source and tune file each stretch of the run used), `.log`. A scan of `.spectra`:
- `u8` bits of a run length, `u8` bits of a value, then `u32` each: values, runs, bytes of the bitmap;
- the bitmap, a bit for each run: 1 is a run of zeros, 0 a run of the next value;
- the run lengths, then the values, packed from the least significant bit, each list from a new byte;
- `u32` number of small steps, 4 bits for each value (how many steps follow it), then the steps, `i8`: a point within 127 counts of the one before is written as their difference and is in no run.

The parts fill the scan and give a value to each point of the axis: a scan that does not is refused, alone. A scan with too many counts to get smaller is a plain `u32` for each point: its size is 4 times the points. The values are the intensities without decimals, so their sum is below the total of the file by about half a count for each point: the index has the sum.
- `.spectra` is not held in memory: `mzlab_core::zipread::Seek` keeps the state of the inflate every 4 MB and reads from the nearest one.
- A run of zeros gives its first and last point.
- A copy cut short has lost the list of the zip: its files are found by their headers, and the scans that are whole are read. In a long run `.spectra` is the last file and its packed size is written after it.
- A scan the program could not write is in the list all the same, and the next one starts at its place, before its end: it is left out and counted as lost (`SPECTRUM_DAMAGED` when the file is not cut).
- Not seen: `storeAsFloat` true (refused), selected ions (SIM), polarity switching, more than one `.scans` in a file, more than one step after a value (read as a chain).

## Pixels
A pixel is `IMS:1000050 position x` and `IMS:1000051 position y` in the mzML, from 1 (`ion-image.md`). A row of the MIBIscope has x = 1 and its number as y.

## Damaged and cut files
What is before the cut is read, and the spectra or traces that are not whole are counted. `.mcd` needs the text at its end. A file with nothing to read is `err.file.exchangeDamaged`, with the part that does not add up in the detail.

## On the page
`.bin`, `.pos`, `.im` and `.op` are endings of other files too. A reader takes one only when its start makes sense. An `.xml` goes to the module only when it has `<prawn_file` (`variante` in `lettori-modulo.js`). A `.raw` that starts with `SOFH` takes the ending `.trift` on the page (`.TRIFT` for `.RAW`), as `.penx` in `small-formats.md`; the reader gives the name back. The app opens `.epos`, `.mcd` and `.sac` with a double click, not the common endings.

## Checks
- `tests/rare.rs`, `reader_mutations.rs` and the fuzz target `lettori_rare` use the writers of `tests/common_rare` (invented numbers). `tests/test_lettori_parita_rare.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_rare.py`.
- Public files read again by a separate program, with equal numbers: 1 `.epos`, 1 `.RHIT`, 2 `.bin`, 1 `.mcd`, 2 `.im` (one for each byte order), 2 `.sac`, 3 lines of Nu images (34,160 spectra), 1 `.op` with 110 spots, 1 `.xml` with 47. The one public TRIFT file has the same count in every bin as the spectrum published with it.
- Not seen: TRIFT files of other versions, with negative ions or with sputter cycles, `.pos` from an instrument, `.im` of an IMS 1280, other CAMECA files (`.is`, `.dp`), Quadstar files other than analog scans. The `.HITS` of an atom probe is not read: it holds the raw words of the timing electronics, with no mass and no public description; export `.RHIT` or `.epos`. It is refused by its name with `err.file.atomHits`, which says so (`refusal.rs`; on the page `why` in `formati-noti.js`).
