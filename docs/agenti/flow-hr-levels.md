# Levels and m/z tolerances of a high-resolution Flow run

The steps `features.detect`, `features.align` and `features.gapfill` of a plan take from the files every value the plan leaves out. A written value wins. Outside Flow (`mzlab-cli features`, the panel of the site) the constants of an Orbitrap stay; a file whose own minimum height is 10 times lower or more gets the notice `warn.features.levelsHigh` with its numbers (#7367). A profile file is judged on its centroids (`lr_note::levels_high`), and the hint of the CLI takes its numbers from the notice (`Note::own`).

| Value | From | Bounds |
|---|---|---|
| `det.floor`, floor of the filling | noise lump of the MS1 intensities of each file: mode + 3 sigma, at most 3 times the mode (`params_height.rs`) | none, also below the old constant |
| `det.min_height` | 10 times the mode of the lump | none |
| `det.mz_tol` | scatter of the centroids of the ions the detection keeps, on the weak ones (up to 3 times the measured minimum height; all of them when those are too few), 4 robust sigmas (`mzscatter.rs`) | 6 to 40 ppm |
| `ali.ppm`, `ali.max_ppm_span`, `gap.ppm` | offset of each file against the one with most features, and scatter inside a file, on the ions the files share (`mztol.rs`) | from 5, 10 and 5 ppm to 20, 40 and 20 ppm |

- Fourier-transform files with uneven scans (`noise_of`, #7346): the noise is written divided by the fill time, so it rises with the ion current. When the lump is wider than 0.45 decades its mode lies on real ions. The mode is then the median noise of the single scans (the 20th percentile of each, a scan counting for its peaks), if lower. Estimate step, detection and preview share the function.
- On a Fourier-transform file a tolerance above 10 ppm (`mzscatter::FOURIER_MAX`) comes from neighbours in the windows read: the constant stays.
- `Recipe::set_mz_tol` scales the channels, the isotope steps, the quality and split windows and the family windows with `det.mz_tol`, each at its old ratio. At 6 ppm nothing changes and the recipe text is the old one.
- The scatter grows as an ion gets weaker, several times over on a time-of-flight file. A tolerance read on the strong ions breaks the traces of the others.
- They are read on the scans of the polarity the plan writes, or on all MS1 scans when it writes none, as the detection does (`run_levels.rs`).
- Too few ions (5 ions and 40 centroids in a file, 20 ions shared by two files) or no noise lump: the constant stays.
- `flow auto` lists these values as `estimate`: they are measured at the run. The numbers and their evidence (`sigma_ppm`, `centroids`, `offsets_ppm`, `pairs`) are in the `estimates` of `prov/1`.
- One code for site, app and CLI: every alignment path goes through `mztol::resolved` (`resolved_tables` for tables in memory). A new path must do the same, or its bytes differ.
- The unit axis is not touched: see `mzfeat-lr.md`.
- Isotopes (`isogroup.rs`): the step of two 13C must fit the averagine, and a step of +2/z at charge 2 or more needs the M+1 peak. So a labelled 13C ion two units above a weak neighbour keeps its own row.
- **Measured once** (`mzlab_feat::known`): the noise, the scatter and the mass defect of a section are kept for the next step that makes the recipe of the same file.
  - The key is the CRC-32 of the ten arrays of the section (`Index::whole_sums`), never a name. An index with no sums and a view (lock mass, one experiment, joined FAIMS cycles) are measured each time.
  - `flow run` keeps them for its process. In the page `known_take` and `known_put` of the `hr` `.wasm` pass them between the workers (`TP_Mine/files/feat-known.js`; `pool.known` is the store of the page, used by `kit.ask` too).
  - A new number measured on a section goes through `known::or_measure` with a question of its own. Tests: `known_tests.rs`, `test_feat_known.py`.
- Tests: `params_height_tests.rs`, `mzscatter_tests.rs`, `mztol_tests.rs`, `isotopes_tests.rs`, `flow_area_tests.rs`, `flow_parity_data_tests.rs`.
