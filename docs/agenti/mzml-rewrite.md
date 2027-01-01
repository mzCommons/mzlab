# An mzML written again (`file mzml`)

`crates/mzlab-lettori/src/mzml_rewrite/` (feature `mzpeak-write`, in the `.wasm` module `valida`): `write(src, size, out, step)` turns an mzML into the best mzML it can be. One function for `mzlab-cli file mzml` (`mzml_cmd.rs`, `mzml-write/1`, exits in its `--help`), the app (`rpc_mzpeak.rs`, `fmt: "mzml"`) and «Save as mzML (reindexed)» of the menu of an mzML in Data (`write_mzml`, `save-mzpeak.js`). Same bytes.

## A copy, not a reading
The elements are copied. The readers keep only what the program uses: an mzML made from what they read would lose a second `instrumentConfiguration`, a `processingMethod`, the groups and the arrays they do not know. The text of `<binary>` is copied as it is; the first pass decodes it only to see that it can be read (`mzml::unreadable` of `mzlab-core`). zstd and unknown compressions need no decoder: their base64 alone is looked at.

Two passes in constant memory over the text as `Mend` gives it (UTF-8, every broken place marked with `<mzlab-torn/>`):
1. `plan.rs` finds the edits of the structure: true counts, elements to leave out, tags to close, the software and `dataProcessing` lists.
2. `copy.rs` writes the file through `IndexedOut` (`mzmlwrite/indexed_out.rs`, shared with `reindex`): offsets, `indexList`, `fileChecksum`.

## What changes
- The index and the checksum are always new. The declaration says UTF-8 (a UTF-16 or Latin-1 file is converted). A namespace prefix goes.
- `count` of a list is the number of its elements. A repeated or missing id gets the one the mzML writer would give; `index` runs from 0.
- A term gets the name `term_today` has for its accession when the name in the file is a former one (`is_former_name`). A name that never belonged to the term stays: the accession may be the wrong one of the two, and `file validate` tells it. The `version` of the PSI-MS `cv` is the one of the table.
- Every character outside ASCII in a tag is written as its character reference, as `MzmlWriter` does for every mzML (`mzmlwrite::ascii_refs`): MZmine 3 takes character offsets for byte offsets. Comments and CDATA stay as they are (a reference means nothing there); `reindex` copies `<mzML>` byte for byte.
- One `processingMethod` of mzLab in every `dataProcessing` (`mzlab-rewrite`). A file that this version wrote comes out the same, byte for byte.

## A damaged file
- An item whose arrays cannot be used is left out like a broken one: broken base64, zlib or Numpress, or m/z (time) and intensity of two lengths. A wrong `defaultArrayLength` over two arrays that agree stays.
- A `chromatogramList` that loses every chromatogram goes: the schema wants one at least.
- A spectrum or chromatogram with a broken place in it is left out whole; every other one stays. `lost` counts these and the ones the list declares but does not hold. `cut`: the file ends before `</mzML>`; the open tags are closed.
- A tag whose attributes are not XML (`tags::is_sound`) counts as broken.
- Refused: a damaged header or no whole spectrum and chromatogram (`err.file.xml`), a 0.99 draft (`err.file.mzmlDraft`): its elements have other names.
- What the schema wants and the file never had (`softwareList`, for example) is not made up: `file validate` still lists it.

## Checks
`crates/mzlab-lettori/tests/mzml_rewrite.rs` (a cut at every byte, six kinds of damage along the run), `mzpeak_cmd_tests.rs`, `tests/test_mzpeak_write_wasm.py` (site = CLI), `crates/mzlab-desktop/tests/parity_mzpeak.rs` (app = CLI), `tests_e2e/e2e_mzpeak_save.py`. On real files: `cargo run --release -p mzlab-lettori --features tutte --example mzml_rewrite OUT FILE...` says for each what changed and whether a second rewrite gives the same bytes. On 31 Dec 2026: 557 files, 542 written and all stable; the others are drafts or not mzML.
