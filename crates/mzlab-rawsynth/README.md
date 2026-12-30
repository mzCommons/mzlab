# mzlab-rawsynth

Synthetic Thermo `.raw` files with invented numbers, for the tests and the speed benches.
One writer in place of a copy of the layout in every test. `tools/raw_layout_check.py` compares its layout with a real file.
Development only: no crate of the product, the site or a `.wasm` depends on it.

A file of this set says how a reader behaves, never that a format is understood. `tools/rawsynth_msconvert.py` gives the set to MSConvert: it opens every file
but `lcq_v17.raw`, which it refuses, so that file only tests the paths of the reader. Compare with real files before you call a version verified.
