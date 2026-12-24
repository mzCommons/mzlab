# A saved run and a new library (`library-revision/1`)

`mzlab-cli flow report RUN --lib NEW...` searches the spectra of a saved run again with another version of its library and tells what changed. `RUN` is a run folder or a `.flowpkg`. It is only read: nothing in it is written and no peak is integrated.

## The parts
- Engine: `mzlab_feat::flow_reports::search` (`revise`; `search/side.rs` holds the candidates of one side). It takes the record, the attribution table and the files at hand, each found by its SHA-256. It calls the matcher of the step (`mzlab_lib::flowmatch`), the rule of `annot.level`, and `flow_reports::libraries`, which compares the two sides.
- CLI: `crates/mzlab-cli/src/flow_report_libraries.rs`. It finds the inputs and builds the spectra of `table.match`.
- Site: `flow_library_revision` of the `attributio` module. App: route `flow/library-revision`. Both take one packed buffer (`revise_packed`) and give the text of the CLI without the final new line.
- Page: Flow, Reports, "Library changes" (`flow/lazy/flow-button-library.js`), for the last batch and for an opened package. It asks `needs_packed` first (site: `flow_library_needs`; app: the same module), which lists the searches, their attribution table and what the spectra need.
- The page then makes the spectra (`F.batch.libraryRows`): the site from the indexes in OPFS, the app through the route `flow/library-rows?step=ID`, whose binary body is the package. The page shows the rows that changed and saves the document of the CLI.

## Where the spectra come from
- `spectra.match`: the spectra file of the record.
- `table.match` keeps no spectra. They are made again from the table, the samples and the indexes (`rows_mgf`). The CLI takes the `.mzidx` of the run folder, or builds them again from the raw files of `--in`.
- An index holds the name of the file it was made from. In the automatic plan of the app and of `flow batch` that file is the output of `spectra.centroid`, so when the raw file alone does not give the recorded bytes the CLI runs the saved plan again up to the index (`made_again`). Each index must have the SHA-256 of the record, else the answer is `missing_source_spectrum`. A package holds no indexes, so it needs `--in`.

## The baseline
- `search.baseline` is `archived` when the saved hits are used. This needs the same version of mzLab as the run, and the levels of the run must come out byte for byte from its files.
- Otherwise `--old-lib` is needed. Its SHA-256 must be the one of the record. It is searched too, and `search.baseline` is `searched`. A review stays bound to a row only if that search gives what the reviewer saw.

## The answer
- `library_before` and `library_after`: the SHA-256 of the library, or of the list of them when a search has several files.
- `search`: the instance, the baseline, the version of the program and the SHA-256 of the record.
- For each row: candidates with `key` and `name`, `gained`, `lost`, `stable` or `rank_changed`; `newly_ambiguous`; score, evidence and level before and after. Equal scores share a rank, so the order of the records in the file changes nothing. A hit pushed out by `top_n` is not `lost`: the search is repeated with a longer list. The run's own `top_n` holds for new candidates, so with `top_n` 1 a new tie is not seen.
- `review_after` is there only where nothing changed. The run keeps its own review.
- `status` is `unavailable` with a `reason` when nothing can be compared: `no_library_search`, `more_than_one_library_search` (use `--search`), `missing_archived_hits`, `missing_source_spectrum`, `missing_level_inputs`, `not_the_library_of_the_run`, `baseline_not_verified`. The exit code is 0.

## Tests
`crates/mzlab-feat/src/flow_reports/search/tests.rs`, `crates/mzlab-cli/src/flow_report_libraries_tests.rs` (folder, package and packed buffer give the same bytes; the run keeps its SHA-256), `crates/mzlab-desktop/tests/parity_flow_library.rs`, `tests/test_flow_library_wasm.py`, `tests_e2e/e2e_flow_library_revision.py` (the page saves the bytes of the CLI).
