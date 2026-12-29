# MS2 pseudo-spectra from DIA (`dia.rs`)

From a DIA run (SWATH, MSE) it derives one MS2 pseudo-spectrum per feature: the fragments whose trace follows that of the precursor. Off by default in the step, on in the `dia` preset of `flow auto` (`features` = the table, then `spectra.match` and `annot.level` when a library is given); no MCR deconvolution (`deconvolve.rs` stays DDA-only).

## Engine: `crates/mzlab-feat/src/dia.rs`
- Pure functions on slices (`DiaScan`, `Prec`, `DiaParams`), no files or threads, sums in a fixed order: native and WASM give the same bits. `pseudo_ms2(scans, precs, params) -> Vec<Pseudo>`; peaks `(m/z, intensity at the apex, correlation)` in m/z order. Scans must have their peaks in m/z order.
- Per precursor: window = the MS2 window that contains its m/z (the one with the nearest centre; `iso` absent = all ions, MSE); cycles = MS2 scans of that window with RT in the interval (fewer than `min_points`: no pseudo-spectrum); precursor trace = maximum of the MS1 scans within `frag_ppm`, interpolated onto the cycles; candidates = peaks of the cycle at the apex >= `min_rel` x base peak; kept if Pearson >= `min_corr` and apex within `max_shift` cycles (defaults 0.9; 5; 1; 10 ppm; 0.01).
- Of the kept peaks within `frag_ppm` of each other only the highest stays: a Bruker frame lists the bins beside a peak as peaks, and each repeats the fragment.
- Saturation (`fragment_trace`): a strong ion saturates the detector of a TOF and is written tens of ppm too heavy at the top of its peak only. A fragment of at least 10 % of
  the base peak that does not follow the precursor is read again from `3 x frag_ppm` below to `frag_ppm` above. Without this the base peak of the best spectra of a SWATH run is
  lost while its 13C peak stays. A wider window for every fragment gives the same strong ones and more false ones.
- No fragment is heavier than its precursor: the peaks above `charge x m/z` + 4.5 Da (the isotopes of the precursor) are left out, by mass and not by m/z: a fragment of a doubly charged ion can lie above its m/z. A row of unknown charge counts as charge 1 when under a quarter of the known charges of the table are 2 or more; else, and when no charge is known, nothing is cut. Without this an MSe spectrum fills with the ions that elute at the same time. The record has the charge of the row in `CHARGE`.
- Several energies (`energies`, Agilent All Ions at 10, 20 and 40 eV): the scans of one window at different energies in turn are one cycle, and each fragment is read at the energy
  that gives it the most. Without this the trace jumps at every scan and nearly no fragment follows the precursor. A window with one energy, or that changes it once, is read as before.
- Sliding windows (Bruker Synchro-PASEF): each mobility scan of a frame has its own window, so tens of them hold one precursor. When a frame has more than two, `Lane::sliding` sums all the windows on the precursor between two MS1 scans, over all the frames: the file does not say which frame isolates it at its own mobility.
  Taking only the frame with the most signal was tried and discarded: more fragments, but far more false ones with the MS2 scans moved in time.
- Polarity: windows, cycles and the MS1 trace are read in one polarity (`DiaScan.pol`); in a run that switches, a precursor takes the polarity where its MS1 trace is the highest (test `windows_are_grouped_per_polarity`).

## CLI: `spectra.ms2@1`
- Parameters `dia_pseudo` (false), `dia_min_corr` (0.9), `dia_min_points` (5), `dia_frag_ppm` (10). With `true` the `features` port is required (absent: `err.flow.port.missing`, `port=features`); RT interval = RT ± `rt_tol` (see below); one MGF record per feature with a pseudo-spectrum, TITLE `<file>.<id>.pseudo`, PEPMASS = the feature m/z, RTINSECONDS = apex. DDA MS2 scans are not written. With `false` the output is the usual one. Isolation window read from `MS:1000827` ± offset `MS:1000828/9`.
- The other ions of a row: a `.mzfeat` "per family" has one row for all the ions of a compound, and the row can bear the m/z of an ion made in the source.
  - Each other ion that can name the row (`row_ions`: M, adduct, dimer, undetermined; the rule `table.match` has in DDA) has its own pseudo-spectrum, `SPECTRUMID=<row>@<m/z>:<role>:<m/z of the row>`, with the times of the row. `spectra.match` ranks its hits with those of the row and the hit names the ion.
  - Two compounds that elute together can end in one row, and in DIA they share a spectrum too: a hit of another ion counts only when the library spectrum has the ion of the row among its peaks (`Ion::admits`). A row named by a sodium adduct gets no name this way. A CSV table has no such ions.
- `SCAN_WINDOW=lo hi`: the range the MS2 scan recorded. A SWATH scan that starts at m/z 100 cannot show the fragments below it, which are often the base peak of the library spectrum: `spectra.match` leaves out of the comparison the library peaks outside the range (`Query::recorded`) and gives the score against the whole library spectrum in `score_measured`. `library_peaks` counts them all.
- Lock mass: the scans of a Waters reference function take no part, written as MS1 or as MS2. `mzlab_core::lockmass` holds the rule, one for the scan table and for this step (`lock_scans`). An MS2 with no isolation window counts as full range here.
- Edges: with `rt_range:min` and `rt_range:max` in the table (`Prec.peak_s`) the apex is that of the peak between the edges, or the maximum the trace climbs to from there when the file elutes a little off. The cycles compared stay RT ± `rt_tol`, or the peak and half a width on each side when that is wider, and stop at another peak of the same m/z. A row without edges keeps the highest apex of RT ± `rt_tol`.
- Do not compare over the peak alone: 5 to 10 cycles with no baseline let chance fragments in. Check a change with a decoy: the same file with the MS2 scans moved by tens of seconds must give almost no fragment.
- Tests: `crates/mzlab-feat/tests/dia_pseudo_lock.rs` (lock mass, edges, late file), `crates/mzlab-feat/tests/dia_pseudo.rs` (synthetic batch: 600 s, 4 windows, 40 precursors, 8 interferents per window at apex delta 6-12 s, background and isolated peaks), `crates/mzlab-cli/src/flow_ms2_dia_tests.rs`.

## Measures on the synthetic batch (fragment by fragment, within 10 ppm)
recall 0.981 (true fragments with apex intensity >= 3x noise), precision 0.995, precision on co-eluting pairs 0.994.

## Limits
- Isomers that elute together (apex delta 0): the fragments end up in both (asserted by the test).
- Overlapping fixed windows: the window with the nearest centre wins, they are not merged.
- Unit resolution not tested. Real files tried: Waters MSe (all ions), SCIEX SWATH, Thermo Astral and Bruker diaPASEF windows.

A DIA run with a gradient is an infusion only if its name says so without doubt (`infus`, `syringe`): `direct` or `fia` in the name of the file is not enough (`words_of` in `infusion.rs`).
