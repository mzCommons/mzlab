# Waters MassLynx methods (`.EXP`)

Reader `crates/mzlab-core/src/labmethods/exp.rs`: the bytes become the `Method` a `.dam` gives (`maker` "Waters"), so `check_against` (`methodcheck.rs`), the Method window, the list of methods and `mzlab-cli method check` need no branch of their own. The general rules of loaded methods are in `method.md`.

## Format
Plain text, CRLF, one `Key,value` per line (the value may hold commas: split at the first one). UTF-8 or the code page of the PC.
- `GENERAL INFORMATION` is the first line and tells the format. Read: `ExperimentDuration` (min, the run time), `NumberOfFunctions`.
- `FUNCTION n` opens a block. `FunctionType`: `MRM`, `SIR`, `MS1 Scan`, `MS2 Scan`, `Daughter Scan`, `ScanWave DS`, `Survey Scan`, `Tof MS`, `Tof MSMS`, `Fast DDA`, `MSe Continuum`. Also `FunctionPolarity`, `FunctionStartMass`, `FunctionEndMass`, `FunctionOnOffState`.
- Channels of MRM and SIR: `Mass(amu)_i`, `Mass2(amu)_i` (MRM only), `Dwell(s)_i`, `CollisionEnergy(V)_i`, `CompoundName_i`, as many as `NoOfChannels`. The key ` AutoDwell_i` starts with a space.

## Rules
- A value the method leaves to something else is absent: the energy with `UseTunePageCE` (`TOFUseTunePageCollisionEnergy`) or a ramp, the precursor with `UseSampleListSetMass`. The energy and the set mass of a function that makes no product ions are not read (the file writes them anyway).
- Fewer functions than `NumberOfFunctions`, or channels than `NoOfChannels`: the file is cut and is refused with the counts (`err.dam.unreadable`, exit 4), never read as a shorter method.
- A SIR ion has no Q3 (`NaN` in `Transition`, absent in the JSON) and matches a SIM trace by its m/z. Its row is `chk.ion`.
- A function with `FunctionOnOffState,0` is left out. No file seen so far has one: the meaning is taken from the name.
- Not read: cone voltages, time windows of the functions, energies of MSe and Fast DDA.

## Where the file lives
`labmethods::KEPT` (`.dam`, `.exp`): kept with the data files, in OPFS on the site (`rust-worker-lab.js`, `lr.js`, `METHOD_FORMATS` of `shell.js`) and in the store of the app (`lab_sync`). A `.meth` is a method of the session only.

## Checks shared with the other formats
- A method that mixes transitions and scans is compared with the part of it the item is made of (`check_against`, all formats).
- The diode-array row needs a method that describes one: only a `.dam` does.
- `labmethods::document` gives the `method/1` of the preselected method with its own `origin.format` (`sciex-dam`, `waters-exp`, `thermo-meth`).

Tests: `exp_tests.rs`, `method_check_tests.rs`, `rpc_metodo_tests.rs`, `e2e_load_exp.py`; files from `tools/exp_sintetico.py` (invented values). Public real methods carry no licence: study them, never copy them here.
