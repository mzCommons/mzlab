# Range copy of a `.wiff.scan` into OPFS (PR 5 of the wiff chooser plan)

Plan, dialog and `--sample`: `wiff-sample-choice.md`.

## What it does
- When the chooser leaves samples out, the page copies to OPFS only the byte ranges its chosen samples need, not the whole `.wiff.scan`. The `.wiff` (container, small) is always copied whole; the skipped sections stay zeros in the OPFS file (`truncate(size)` after the ranges), so every offset the reader uses is unchanged.
- One planner in Rust, `mzlab_core::readers::ranges::plan` (`Listing.sections` from `wiff/listing.rs`: id, start, end of each section, from the container and the `Idx` index, the data file is never read): the ranges are the head before the first section, the chosen sections (a section runs to the start of the next one, the last to the indexed end) and the tail after the indexed part (sections the index lacks, padding); touching ranges are joined. An id the file does not have is `err.sample.unknown`. A reader with no section positions gives every member whole.
- A section never ends before its own last block: in every real file that block passes the start the index gives for the next section by 20 bytes.
- Same bytes from three routes: engine `.wasm` `sample_ranges(names, sizes, read, text)` (worker op `natplan`, page `nativePlan`), CLI `mzlab-cli sample select FILE --sample LIST --ranges [--json]` (schema `sample-select/1` plus `bytes`, `total`, `tag`, `members[].ranges`; exit 0, 2, 4, 5), and the app. Test `tests/test_sample_ranges_parita.py` (Node wasm = CLI bytes, errors, one sample leaves the rest out).
- JS only wires I/O: `shell.js` asks the plan for a partial choice and puts `ranges` in `mzlabNat`; `rust-nativo.js` `copyMember` writes a member with ranges through `putSparse` (`archivio.js`) and takes no fingerprints from the copy. If the plan fails the whole pair is copied and a note says so (`pick.rangeFailed`).
- With the dialog open each ticked sample is copied ahead from its own plan (one store per sample, `wiff-sample-choice.md`, «Copy ahead»); Open then reuses those stores.
- One store per sample only while the file's sample count times its biggest member is at most 256 MiB (`WC_APART`, `wiff-choose.js`). Over it nothing is copied ahead, and Open copies the chosen set once, as one partial store (the whole pair when every sample is chosen).
- A `variant` pair (the readers module's probe, asked once by `shell.js`) is not copied ahead: the module reads it from the user's File and the copies would be thrown away.

## Proof
`crates/mzlab-cli/src/sample_ranges_tests.rs`: a `.wiff.scan` that holds only the planned ranges (zeros elsewhere, synthetic `tools/wiff_grande.py`) converts the chosen samples to the bytes of the whole pair, except the two identity lines (below).

## Not here (owner)
- Identity of a partial copy (Q4): the site gives its mzML writer the SHA-1 of the user's files (`to_mzml_with`, `sha1`), taken from the File while the ranges are copied, so `sourceFile` and `fileChecksum` are those of the whole pair (`tests/test_wiff_scarica_mzml.py`). The test above hands the engine a partial copy without that value, so there exactly those two lines differ. Not covered: a tab closed before the hash ended, with no user File left to hash.
- The app reads files in place and copies nothing, so it has no OPFS range copy; it only prints the same plan (`--ranges`). Technical limit, not a gap.
- Browser quota: Chromium counts a sparse OPFS file by its size, not by the bytes written (measured with `navigator.storage.estimate()`), hence the limit above. Other browsers were not measured. `ensureRoom` counts the bytes written; a copy the browser then refuses is read in place.
- Screenshots: no UI change (the dialog is unchanged), so none. The owner's Analyst «Open Data File» screenshot is still pending.
