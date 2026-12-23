# Shimadzu LabSolutions methods (`.lcm`)

Reader `crates/mzlab-core/src/labmethods/lcm.rs`: the bytes become the `Method` a `.dam` gives (`maker` "Shimadzu"), so `check_against` (`methodcheck.rs`), the Method window, the list of methods and `mzlab-cli method check` need no branch of their own. Where the file lives and the checks shared with the other formats: `method-waters.md`. General rules: `method.md`.

## Format (triple quadrupoles, 8030 to 8060)
OLE2 container, read with `ole.rs`. Stream `GUMM_Information/ShimadzuLCMS3030.1/GUM.METHOD`: UTF-16 XML. The value `Mass` is `size TAB 1 TAB hexadecimal digits`: the spectrometer part, `size` bytes, little-endian. A `.lcd` run holds the same stream, and the same bytes in `TLM Raw Data/Mass Parameters`.
- Header: 260 bytes, u16 at 254 = number of events. The blocks follow. Each one begins with its own length (u32, itself included) and its version (u16).
- One event: a block of 156 bytes, one of 186 or 194 (settings), some of 16 and 18, one of 100 or 108, then one of 110 per transition, then one or two of 16. The last block of the file is cut: the walk stops there.
- Event (156): number u16 at 6, compound name at 12 (ends at the first zero), start and end in ms (u32 at 140 and 144), type u16 at 148 (15 MRM, 14 product-ion scan, the codes of the raw records), polarity u16 at 150 (0 positive, 1 negative).
- Transition (110): Q1 and Q3 × 10,000 (u32 at 6 and 10), pause and dwell in tenths of ms (u32 at 14 and 18), pre-rod bias of Q1 and Q3 in mV (i32 at 30 and 74), collision energy in mV (i32 at 98).
- Settings (186 or 194): Q1 from and to, Q3 from and to, × 10,000, in the four u32 that start 100 bytes before the end. In an MRM event they are the defaults and are not read. A product-ion scan has the precursor in Q1.

## Rules
- The energy has the sign of the polarity in the file (negative for positive ions) and some files store it 1 mV short: it is read as a magnitude rounded to 0.1 V.
- The run time is the end of the last event. It is the acquisition time of the spectrometer, not the pump time.
- Fewer bytes than `size`, or events than the header states: the file is cut and is refused with the counts (`err.dam.unreadable`, exit 4), never read as a shorter method.
- An event of another type (Q1 or Q3 scan, SIM, precursor ion, neutral loss) is refused with its code: no file seen so far has one, and a method read in part would report false differences.
- The method of another spectrometer (`ShimadzuLCMS2020.1`, `ShimadzuLCMS-Q-TOF.1`: other layouts, no public `.lcm`) is refused by name.
- Not read: pump program and oven (`ShimadzuLC.1/GUC.1.METHOD`), pre-rod biases, the time window of each event, source settings (`Ifs`).

## How it was verified
The part inside four public `.lcd` runs of three models (8030, 8040, 8060) was read with this reader and compared with the records of the same run: number of events, Q1 and Q3, polarity, type, and start and end of the events agree in all of them. One public `.lcm` has the same layout.

The reader of the runs uses the same part (`labmethods::shimadzu_method`): each MRM channel of a `.lcd` takes `ce=`, `dwell=` (ms) and `name=` from the transition at the same event and the same place, when
the masses agree to 0.01. A run whose method cannot be read keeps its channels without them. Test: `crates/mzlab-lettori/tests/shimadzu_synthetic.rs`.

Tests: `lcm_tests.rs`, `method_check_tests.rs`, `e2e_load_exp.py`; files from `tools/lcm_sintetico.py` (invented values).
