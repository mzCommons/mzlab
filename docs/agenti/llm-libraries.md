# The assistant and the spectral libraries (`library_list`, `library_download`, `library_use`)
Code: `flow/lazy/flow-llm-libraries.js` (`F.llmLibraries`), `mzlab/web/libreria-prendi.js` (`LIB.offer`, `LIB.take`), schemas in `crates/mzlab-llm/src/tools_library.rs`. General guide: `llm.md`.

- `library_list`: the packages that `lib-default/1` (`mzlab_lib::pick`, the rule of the window and of `lib default`) picks for the open files, with size, licence and caution, the other packages, and what is installed.
- `library_download`: without `ids`, the picked packages. It asks nothing: the card shows name, size, licence, caution and progress, with "Stop download". "Stop" of the assistant stops it too.
- `library_use`: gives the installed libraries of the ion mode to one match step (`F.installedSet`, the button "Use installed libraries"). An input that adding the step left without a file goes away. It is an edit of the plan, so L1 asks once per request.
- Files without MS2: `err.llm.lib.ms2`, and no request for a package leaves.
- A stopped or failed download answers `err.llm.lib.download` with the reason and with what was `downloaded` before it. The engine keeps the verified pieces for the next try, never a partial library in the list.
- A file of the user with the name of a package is never replaced (`err.llm.lib.own`).

## Site and app
`LIB.take` is one door: the worker of the page on the site, `lib_download` and `lib_cancel` in the app. `turn` runs one download at a time, also with the Libraries window. The command line has the choice (`lib default`) but no download of packages.

## To the table
- `flow_run` first writes the sample lists that hold nothing from the files open in Data (a list the user wrote stays), and returns `not_run` with the reason of each step that waited.
- `flow_read_result` on a `candidates` port gives the best candidate of each query (`candidates/1`), highest score first, after the consent for the rows.

Proof: `tests_e2e/e2e_llm_libraries.py`, `tests/test_llm_libraries.py`, `tests/test_llm_tool_handlers.py`, `cargo test -p mzlab-cli --lib llm_tools`.
