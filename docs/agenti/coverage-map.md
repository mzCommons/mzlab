# Coverage map: the code no test runs

The map lists the functions that no test enters. It says where to look for a bug, not whether a change is good: no threshold, no required check, nothing on a pull request.

## Measure

- **On GitHub**: Actions > `coverage` > Run workflow (`.github/workflows/coverage.yml`, by hand only). The tables are in the job summary, the full lists in the artifacts `coverage-rust` and `coverage-page`.
- **Rust**: `python3 tools/coverage_rust.py rust.json`. It reads the `cargo test` lines of `rust.yml`, builds them with `-C instrument-coverage` in `target/coverage` and runs them. It needs `rustup component add llvm-tools` and about 25 GB of disk.
- **Page**: `python3 tools/coverage_page.py --site`, then `python3 tools/coverage_page.py page.json`. The first prepares `site/` with the published `.wasm`; check out the commit it names for an exact pair. `cargo` and `wasm-bindgen` (`python3 tools/ci_tool.py wasm-bindgen`) must be there: about 60 browser tests skip without them. The second runs `tools/verifica.py`; options after `--` go to it (`-- --site-ready --only e2e3`).
- **Tables**: `python3 tools/coverage_map.py --rust rust.json --page page.json --top 20`; `--json` prints every function never run, one per line.
- **Private data**: with `--data DIR` (the private data repository), a Rust test that had no data runs a second time with them. What only that round enters is counted under "Only with private data". The folder must be out of the usual places, or the first round finds it too.

## How it works

- Rust counts by place in the source: a function that ten test binaries compile is one row, run if any of them entered it. The programs a test starts (`mzlab-cli`) count too. Closures count with the function around them; test files and test modules are left out.
- The page counts with the V8 profiler of Chromium. `tools/coverage/hook/sitecustomize.py` goes on `PYTHONPATH` and starts `collect.mjs` beside each browser: the tests are not touched. Workers and the service worker are included.
- The served scripts are shrunk but have the same syntax tree as their source (`js_min_check.mjs`), so function N of one is function N of the other (`functions.mjs`, with the parser that ships inside Node).

## Read it with care

- **Entered is not checked**: a function counts as run even when no test looks at its result.
- **Rust does not see the page or pytest**: code that only a `.wasm` in the browser or a pytest reaches is listed as never run. Look for the function's callers and its command name in `tests/` and `tests_e2e/` before calling it untested.
- **Tests that did not run**: the Rust list "Tests no program runs" names the test files whose feature or system no line of `rust.yml` turns on; the page list names the browser tests that skipped. What only they reach is listed as never run, so read these two lists first.
- **Files no test build compiles**: code behind a feature or a system (`app`, Windows, macOS, `wasm32`) that the tests of `rust.yml` do not build. It is listed by file, without functions.
- **The page is measured in Chromium with synthetic files**: branches for Safari, Firefox, the desktop app and real vendor files show as never run.
- A worker that ends by itself loses at most its last 0.7 seconds.
