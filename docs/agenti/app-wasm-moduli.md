# WASM modules inside the desktop package (wasm-feat)

The app is installed on a computer that may have no internet (owner rule, 9 Dec 2026), so nothing
it needs is fetched from the published site. `update.rs` never downloads `static/wasm/`,
`static/wasm-feat/` or `static/wasm-lettori/`: the native engine answers for them.

## Which modules travel in the package
A few modules have no native route, and the page of the app loads them itself. They carry
`app = true` in `tools/moduli/<name>.toml` (`python3 tools/moduli.py --list-app`): today
`flowplan` and `flowtp`, the plan compiler of the Flow button, 716 kB together.

- `tools/build_app_wasm.sh site/static` builds them as `pages.yml` does (never committed) and
  writes a `manifest.json` that holds those alone (`tools/moduli.py --manifest … --only NAMES`).
  The page asks the manifest for any other module and finds no entry, as on a site built
  without them.
- In `.github/workflows/desktop.yml` the job `app-wasm` builds them once and every `build` job
  downloads the artifact: the bytes are the same on every system, so no runner compiles them
  four times.
- `python3 crates/mzlab-desktop/prepare.py --require-modules` stops a package that has none of
  them. The build jobs of the installers pass that flag; a local build without it only copies
  what the folder holds.

## Which script loads which module
The table `VERDICT` of `tests/test_app_wasm_modules.py` gives a verdict for every page script
that loads a wasm-feat module: `native` (the branch that answers with a route of the app),
`worker` (it belongs to the engine worker of the site, replaced in the app, or to the runner of
the browser), `package` (the modules it names, which must carry `app = true`) or `gap`. A new
script that loads a module fails that test until it has one. `tests/test_app_wasm_guard.py` does
the same for the engine folders.

## Known gaps (#7518)
The result table of the Flow button (`flow/lazy/flow-button-result.js`) and its reports and
package (`flow/lazy/worker-flow-wasm.js`, started by `flow-button-reports.js` and
`flow-button-package.js`) still load the site modules in the app, although the routes
`feat/table`, `flow/reports`, `flow/report`, `flow/package` and `flow/library-revision` answer
them. The page must branch on `MZLAB_DESKTOP` there; until it does, those buttons need the site.
