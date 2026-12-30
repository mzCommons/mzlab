# Waters UNIFI packages (`.uep`)

`crates/mzlab-lettori/src/uep/` (feature `uep`, in the `.wasm` module `misc`). Registry entry `waters-uep`. UNIFI and waters_connect write these files when a user exports injections with their raw data. The format is not public. The layout was worked out from one public package (Vion, MSe without ion mobility, UNIFI 1.9). No code of the maker or of another reader is used.

Numbers are little endian.

## The parts (`package.rs`)
- The file starts with `WATERSPACKAGE`. The header is 100 bytes, then the parts follow each other.
- At the end: an XML index and its length (`u32`), then a note of validation and its length. The index gives the name, the start and the size of each part.
- For each item, in this order: `ITEM_InstanceData.xml` (the result: sample, start time, vial), `SECTION_SectionXml.xml` (`<channels>` or `<expRecord>`, the settings of the instruments), the streams `ITEM_STREAM.` each with its `._StreamMetaData.xml` after it, `ITEM_ItemMetaData.xml` (which sections are of the item).
- A cut file has no index. `scan` then finds the parts by their tags. The part after a stream gives the size of the stream, so a stream without it is lost.

## The channels (`channels.rs`)
- `<channels>` lists first what was acquired, then what UNIFI computed (`derived="true"`), which is most of the XML. The reader stops before the peak lists.
- `MS_SCANNING_BLOCKED` is a function. Its first stream has a row for each scan. The XML names the columns and their types, so the reader assumes no layout. A count with a `<calculation>` is not stored.
- `scansInBlockStream` is 1 in a run without ion mobility. Any other value is another layout: the channel is not read and is named in `method/1`. A package where no channel can be read is `err.file.uepChannels`.
- `GENERIC_2D` is a trace of a device. The times are a start and a step. The pressure has no unit in the file: it is psi, as in the limits of the pump, and is written in pascal.
- `mseLevel` is `LOW` or `HIGH`. The function with `referenceMasses` is the lock mass.

## The points (`run.rs`, `lzrw3.rs`)
- Each scan has three blocks: positions on the detector (`u16`), intensities (`i16`) and flags (`u8`). The row gives their sizes.
- A block is packed with LZRW3 (four bytes of flag: 0 packed, 1 stored). The values are differences from the one before.
- A difference that does not fit has a repair after the packed bytes: place and value, two `i32`. The value replaces the difference.
- Points of zero counts are left out. The reader puts a zero on each side of a peak, as in the other profile readers.
- A scan with no points has empty blocks.
- The flags were 0 in every point seen. They are checked nowhere.

## Position to m/z (`curve.rs`)
- The XML has a table of positions, of their errors and of the true masses. No polynomial is given.
- UNIFI uses a natural cubic smoothing spline: the square root of the m/z against the position, weights 1/error². The stiffness is the one where the bending energy is the trace of the smoother less 2.5. Outside the table the curve is a straight line.
- This gives the masses of the peak lists of UNIFI to 2 parts in 10¹². A polynomial of degree 5 is 0.1 to 0.4 ppm away.

## Lock mass (`lock.rs`)
- UNIFI keeps a table of the reference measured during the run. The correction is true mass over measured mass, on a straight line between two rows, constant before the first and after the last. It is applied to every function except the reference.
- The correction is needed: without it the masses are wrong by far more than the instrument allows. The stored spectra do not have it.
- Without the table (a run not processed) mzLab sums three scans of the reference, takes the centroid of the highest peak within 0.5 of the true mass and corrects in the same way. In the public package the two agree to 0.2 ppm.
- The scan header and the mzML give the correction in ppm. `method/1` says where it comes from.
- It can be turned off: the masses are then as measured, in the spectra, the traces and the mzML (`Reader::leave_lock_mass`, `mzlab_core::lock_mass`). The run and the item say `lock_mass`: `applied` or `off`. A run without a correction has no such field.
  - CLI and MCP: the global `--lock-mass on|off` (`lock_mass_opt.rs`). A file without a correction gives an error, so the choice is never lost in silence. The cache keeps the two indexes apart.
  - Site and app: a row in the submenu «Scan functions» of the file, route `api/lock-mass`, op `lr_lock_mass_set`. The masses are inside the index, so the file is read again. The choice survives a reload.
  - Flow: the param `lock_mass` of `index.mzidx`, `spectra.centroid` and `convert.mzml`. `flow auto` and the page write the choice of the file in the plan.
  - Tests: `lock_mass_opt_tests.rs`, `parity_lock_mass.rs` (app), `tests/test_lettori_parita_uep.py` (module of the site), `tests_e2e/e2e_uep.py`.

## What is written
- One sample for each injection, in the order of the start time. The site and the app open them all as separate runs. `--sample` chooses one in the CLI.
- `function=N process=0 scan=K`, the native id of Waters. The scans of all the functions are in the order of time.
- Level 1 for the low energy and for the reference, level 2 without a precursor for the high energy. A set mass above 0 is a precursor.
- A ramp of collision energy is in the header and as a `userParam`. The `MS:1000045` term has its middle.
- TIC and BPC leave out the reference, which has its own trace.

## Damaged files
- A scan that does not unpack is an error for that scan alone. Scans whose points lie beyond the end of a cut file are counted as lost.
- Anything else that does not add up is `err.file.uepDamaged`.

## Checks
- `tests/uep.rs`, `reader_mutations.rs` and the fuzz target `lettori_uep` use `tests/common_uep`, a writer with invented numbers. `tests/test_lettori_parita_uep.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_uep.py`.
- The public package: every scan of every injection was read. The highest point of each is the one UNIFI stored. The sum is its total within 1 %, except in a few weak scans of the reference.
- Not seen: ion mobility, MRM, MS/MS with a selected mass, UV, negative ions, other instruments, other versions of UNIFI.
