# Waters `.raw` folders that are damaged, cut or incomplete

Reader notes: [waters.md](waters.md). Code: `crates/mzlab-lettori/src/waters/` (`rebuild.rs`, `load.rs`, `mend.rs`, `cuts.rs`). The rest of the folder is always read; what stays out is counted and named.

- Lost function list (`rebuild.rs`): `_FUNCTNS.INF` missing, empty or cut: the functions `_extern.inf` titles (time of flight only; a SIR/MRM function has its Q1/Q3 in the lost file alone) and whose IDX and DAT are there
  are read with a record made from that text (no scan range, no cycle time), with a `meta.notDecoded` notice naming them; with none the folder is refused as before. The reference function: titled reference, or mark 0x08
  in a run with lock spray. A UV function has no title and stays out, counted. On a real MSe run without the file the mass spectra are the same as with it. Test: `waters_variants.rs`.
- Interrupted copy (`load.rs`): an IDX scan that does not fit whole in the DAT is emptied and counted (`warn.file.truncated`).
- An IDX cut short (inside a row, or at a whole row with DAT records past it) reads its whole rows, in the variant whose rows fit the DAT (`idx::read_cut`), and counts at least 1 scan lost (`warn.file.truncated`, notice
  "IDX cut short, N whole scans read").
- An IDX with a damaged block (offsets going back, or zeros at the start next to a DAT with data before the first whole row) reads the rows around it (`mend.rs`): a run of rows is whole when each scan ends at the offset
  of the next, and one run of 3 rows is enough to tell the layout and the record width.
  The row at one edge of the block, whose own bytes nothing proves (A: the last before it, B: the first after it), goes with the block.
  The rows left out keep their place without a time (`Row::unreadable`), so scan numbers do not change; they are counted (`warn.waters.damaged`) and named ("N of M scans damaged in _FUNCnnn.IDX"). Test: `waters_index_hole.rs`.
- Left out whole, rows counted: the function with no whole row (`err.file.indexCut`), with an IDX that does not match the DAT (offsets going back or beyond 2^40 and no run of rows that fits, or all zeros next to data; `err.file.indexCut`) or with
  a missing IDX next to a DAT with data (`err.file.folderIncomplete`); an index that cannot be counted gives "at least 1". Functions with data beyond the list of `_FUNCTNS.INF` stay out with their rows
  (`err.file.functionsCut`).
- `_HEADER.TXT` empty or cut inside a `$$ Cal` row: a scan function with data and without a whole `Cal Function` row stays out (`err.file.headerCut`), never with uncalibrated m/z, unless every one of its scans is stored
  calibrated (bit 0x40 of the mark: the polynomial is never applied to those); the others are read.
- No `_HEADER.TXT`, or one of a calibrated run (a `Cal Date`, a coefficient or another function's line) without a function's `Cal Function` line (cut at a line end): the scans are read with the stored m/z and
  the read is partial, `warn.waters.noCalibration` (`counts.rs`, `no_calibration`; it replaces the other causes, the counts stay). A never calibrated instrument (empty date, no line) loses nothing. Test: `waters_counts.rs`. An unreadable analog trace stays out alone, named ("k analog traces unreadable,
  left out: n (name)"); an unreadable `_CHROMS.INF` leaves the traces out. Test: `crates/mzlab-lettori/tests/cuts_counted.rs` (every cut of every member), `waters_damaged.rs`.
- Side files cut short or with zeros at the end give `warn.file.settingsCut`, all the scans stay: an `.EE` or `.CMP` with fewer channels than the index (records of zeros at the end count as missing), an imaging `.STS`
  without the place of the last scan, an `_extern.inf` with a NUL or without a line end at its end. One cut exactly between two lines is not told. Tests: `waters_losses.rs`, `waters_stage.rs`, `inf_tests.rs`.
- Losses of the analog traces: the notices tell a missing member, a cut one, a list shorter than the members, points left out because their time is out of order, and a trace that ends earlier than the longest (3 steps
  and 1 %). The scans are no measure of that: in a real whole run they go on 2 min after the traces.
