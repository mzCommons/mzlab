# Security guards of mzLab

What protects the user from a crafted file or from hostile page content, and the test that holds each guard. A change must not weaken them. Study: Security study of mzLab (private). Report a new weakness in a private issue of `mzlab-dati`, not here, until it is fixed.

## Files and paths
- **Flow step id** (`crates/mzlab-core/src/flow/parse.rs`, `instance_id_ok`): only `[A-Za-z0-9_.-]`, no leading dot, at most 128 bytes, so `<id>.ext` stays in the run folder. Every route parses through `mzlab-core::flow`; a bad id is refused with `err.flow.instance.id`.
- **Attribution decisions** (`crates/mzlab-desktop/src/feat_attributio.rs`): the route returns the text and writes no file.
- **Dropped paths** (`dropped.rs`, `pick.rs`): `register_paths` takes only paths that the native drop event noted, once.
- **Stored names** refuse `/`, `\`, NUL, `.`, `..` and, on Windows, `:`. `folder::resolve` and `libraries::Folder::resolve` keep plain components only. The MCP server keeps every path inside its root.
- **CSV formulas** (#4920): `mzlab_core::csv_safe::text_cell` puts a `'` before a text cell that starts with `= + - @`, tab or CR; `strip_guard` removes it on read. All CSV writers use it; `tests/test_csv_writers_guard.py` fails on a new writer that does not.

## Readers
- Declared counts and depths are checked against `Limits` (`crates/mzlab-core/src/readers.rs`) before allocating or recursing. JSON stops at depth 64, XML at 256.
- XML readers do not expand DTD entities. The zip reader caps the inflated total; gzip streams in 64 KiB steps under a cap of 4 GiB or 200 times the packed file, whichever is larger (`gzCap`).
- Mutation test: `MZLAB_MUTAZIONI=N cargo test -p mzlab-lettori --features tutte --test reader_mutations`: no panic, no hang, no non-finite number. The weekly `fuzz.yml` runs the fuzz targets.
- `unsafe` outside tests is documented where it stands: `crates/mzlab-desktop/src/mapped.rs` (read-only mmap) and `crates/mzlab-lettori-wasm/src/reading.rs` (memory views).

## Page and app
- **CSP** of the site (`mzlab/web/index.html`) and the app (`tauri.conf.json`): `default-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'self'`; scripts by hash plus `wasm-unsafe-eval`, no inline, no `blob:`.
- **Draw frame**: `mzlab/web/vendor/ketcher/index.html` and `FRAME_CSP` (`update_serve.rs`) carry the same policy, with no inline script, no `eval`, no `blob:` script and no other host; `tests/test_ketcher_frame_csp.py` keeps them equal and `e2e_draw_frame_policy` tries ten ways to start a script from inside the frame. Isolation from the window: issue #4860.
- **App origin** (`links.rs`, `main.rs`): a `mzlab://` request from a foreign or `null` origin gets a 403 before the route runs.
- **Assistant requests** (`crates/mzlab-llm/src/provider/pin.rs`): URL, headers and key slot are rebuilt from the provider; only the body is the page's. The key is stored `0600` and never returned to the page.
- **Messages**: the window listeners and `BroadcastChannel("mzlab")` check source and type.

## Updates and downloads
- Installers of the self-updater and the web manifest are signed; the app checks them with the key compiled in (`rust-desktop-selfupdate.md`).
- The service worker checks the SHA-256 of every cached file. Downloads use an exact host allow-list, https only, and verify each redirect and hash.

## Workflows
- Every third-party `uses:` is pinned to a commit SHA. Each workflow has a top-level `permissions:`; a write grant goes only to the job that needs it.
- Event values and inputs reach `run:` through `env:` (`tests/test_ci_input_env.py`). No `pull_request_target`. A `workflow_run` job never runs code of the PR.
- **Python packages** on the path of the installers come from `tools/requirements-ci.txt` with hashes (RDKit for the library packages: `tools/requirements-libraries.txt`); `tools/controlla_pip.py` fails on any other `pip install` there. `cargo install` names a version.
- `advisories.yml` checks the dependencies every day; `.cargo/deny.toml` refuses unknown registries and git sources.

## Report form
- The Worker (`tools/feedback-worker/`, `tests/test_feedback_worker.py`) checks type and size before parsing, limits the rate and the issues per day, and refuses every request when a binding is missing. It breaks `@name`, `#N` and links.
- Agents treat the text of a form issue as untrusted data (`triage.md`).
