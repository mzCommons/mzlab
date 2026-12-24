"""Every page script that loads a wasm-feat module must say what the desktop app does instead (APP-FEAT-WASM-GAP, #7518).

The app is installed on a computer that may have no internet, so a module the page of the app calls cannot come from the published site: either a native route
answers it (a `MZLAB_DESKTOP` branch), or the script runs in the engine worker of the site, which the app replaces with its native one
(crates/mzlab-desktop/prepare.py), or the module carries `app = true` in tools/moduli/<name>.toml and desktop.yml puts it in the package.
A `gap` is a page that still calls the module in the app although a native route exists: it names the issue that fixes it.
Sibling check on the engine folders: tests/test_app_wasm_guard.py. Survey: docs/agenti/rust-desktop.md, section "Site modules in the app"."""
import re
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOADS = re.compile(r"""wasm-feat/|featManifest\(|featModule\(|["']\./draw-kit\.js["']""")  # draw-kit.js loads `molkit` for the scripts that import it
TREES = ("mzlab/web", "flow", "TP_Mine")
# the engine worker of the site: the app replaces it with crates/mzlab-desktop/shim/desktop-worker.js, so nothing it imports runs there
WORKER_ROOT = "mzlab/web/rust-worker.js"

# What the app does for each script that loads a module. `native`: text that must be in the file, the branch that answers natively. `worker`: it belongs to a part
# the app never runs. `package`: the modules it names, which travel in the package. `gap`: the native route exists and the page
# does not ask for it yet, with the issue.
VERDICT = {
    "TP_Mine/files/feat-desktop-pool.js": ("native", "the pool of the app itself: every step is a route `feat/*`", "feat/"),
    "TP_Mine/files/finder-desktop.js": ("native", "mzFinder of the app, every call native", "rpc"),
    "TP_Mine/files/finder-lr.js": ("native", "the low-resolution Dig: in the app the series is native (`natives`)", "natives"),
    "TP_Mine/files/finder-tabella.js": ("native", "the table of the products, native in the app", "desk"),
    "TP_Mine/files/tpmine-worker.js": ("native", "it imports finder-desktop.js when the page says it is the app", "init.desktop"),
    "TP_Mine/js/25_untarget.js": ("native", "readyNative()", "MZLAB_DESKTOP"),
    "TP_Mine/js/32_pipeline.js": ("native", "the pipeline of the app runs on the native pool", "MZLAB_DESKTOP"),
    "TP_Mine/js/34_pipeline_run.js": ("native", "the same run, native", "MZLAB_DESKTOP"),
    "TP_Mine/js/36_feature_qc.js": ("native", "openNative(a)", "MZLAB_DESKTOP"),
    "TP_Mine/js/50_attributio.js": ("native", "the campaign table comes from the native routes", "MZLAB_DESKTOP"),
    "flow/lazy/flow-web-run.js": ("worker", "the runner of the browser: `available` asks for !MZLAB_DESKTOP"),
    "flow/lazy/flow-web-tp.js": ("worker", "the TP steps of that runner; in the app the engine of `mzlab-cli flow batch` runs them"),
    "flow/lazy/flowplan-wasm.js": ("package", ["flowplan", "flowtp"]),
    "flow/lazy/flow-button-result.js": ("native", "the table of the result is held in the app and read over `feat/table`", "MZLAB_DESKTOP"),
    "flow/lazy/worker-flow-wasm.js": ("worker", "the modules of the reports in the browser; in the app every caller of this worker takes a native route"),
    "mzlab/web/disegno-frammenti.js": ("native", "nativo() on the first cut", "MZLAB_DESKTOP"),
    "mzlab/web/disegno-verifica.js": ("native", "the routes of the app for the checks of Draw", "MZLAB_DESKTOP"),
    "mzlab/web/draw-kit.js": ("worker", "the loader of `molkit` in the site: the two scripts of Draw above import it, and each takes its native branch first"),
    "mzlab/web/figure-scene.js": ("native", "the figure of the app is drawn by the engine", "MZLAB_DESKTOP"),
    "mzlab/web/libreria-worker.js": ("worker", "the library worker of the site; the app reads its .mzlib with the native routes"),
    "mzlab/web/llm/llm-worker.js": ("worker", "the assistant of the site; in the app the native engine answers (docs/agenti/mcp.md)"),
    "mzlab/web/normative-importa-worker.js": ("worker", "libreria-normative.js uses the routes normative/* of the app"),
    "mzlab/web/normative-importa.js": ("native", "the same routes", "normative/import-official"),
    "mzlab/web/reactivity-worker.js": ("worker", "reactivity.js answers with nativeRun in the app"),
    "mzlab/web/reactivity.js": ("native", "nativeRun", "MZLAB_DESKTOP"),
    "mzlab/web/rust-pack.js": ("worker", "`file pack` of the site in a worker; the app packs with the native engine and the command line"),
    "mzlab/web/sw.js": ("absent", "the service worker of the site: prepare.py removes it from the package (a custom scheme registers none)"),
}


def scripts() -> dict[str, str]:
    out = {}
    for tree in TREES:
        for p in sorted((ROOT / tree).rglob("*.js")):
            if "vendor" in p.parts or "esempi" in p.parts:
                continue
            text = p.read_text(encoding="utf-8")
            if LOADS.search(text):
                out[p.relative_to(ROOT).as_posix()] = text
    return out


def worker_closure() -> set[str]:
    """Every script the engine worker of the site imports, directly or not."""
    seen, todo = set(), [WORKER_ROOT]
    while todo:
        rel = todo.pop()
        if rel in seen:
            continue
        seen.add(rel)
        p = ROOT / rel
        if not p.is_file():
            continue
        for m in re.finditer(r"""(?:import|from)\s*\(?\s*["']\./([\w./-]+\.js)["']""", p.read_text(encoding="utf-8")):
            todo.append((p.parent / m.group(1)).resolve().relative_to(ROOT).as_posix())
    return seen


def modules() -> dict[str, dict]:
    return {f.stem: tomllib.loads(f.read_text(encoding="utf-8")) for f in sorted((ROOT / "tools/moduli").glob("*.toml"))}


def named_for_the_package() -> set[str]:
    return {m for kind, *rest in VERDICT.values() if kind == "package" for m in rest[0]}


def test_every_script_that_loads_a_module_has_a_verdict():
    found = set(scripts()) - worker_closure()
    missing = sorted(found - set(VERDICT))
    stale = sorted(set(VERDICT) - found)
    assert not missing, f"no verdict for the app: {missing} (a native branch, or the module in the package)"
    assert not stale, f"verdicts for scripts that no longer load a module, or now run in the engine worker: {stale}"


def test_the_native_verdicts_show_their_branch():
    texts = scripts()
    without = [n for n, v in VERDICT.items() if v[0] == "native" and v[2] not in texts[n]]
    assert not without, f"said to answer natively and the branch is not in the file: {without}"


def test_the_absent_scripts_are_removed_from_the_package():
    gone = [n for n, v in VERDICT.items() if v[0] == "absent"]
    prepare = (ROOT / "crates/mzlab-desktop/prepare.py").read_text(encoding="utf-8")
    kept = [n for n in gone if n.rsplit("/", 1)[1] not in prepare]
    assert not kept, f"said to be out of the package and prepare.py does not name them: {kept}"


def test_every_gap_names_its_issue():
    bad = [n for n, v in VERDICT.items() if v[0] == "gap" and not re.search(r"#\d+", v[1])]
    assert not bad, f"a gap must name the issue that closes it: {bad}"


def test_the_modules_of_the_package_are_declared():
    mod = modules()
    unknown = sorted(m for m in named_for_the_package() if m not in mod)
    assert not unknown, f"unknown modules: {unknown}"
    lost = sorted(m for m in named_for_the_package() if not mod[m].get("app"))
    assert not lost, f"the page of the app loads them and the package carries none (add `app = true`): {lost}"


def test_the_package_carries_nothing_it_does_not_load():
    named = named_for_the_package()
    extra = sorted(n for n, r in modules().items() if r.get("app") and n not in named)
    assert not extra, f"`app = true` and no script of the app loads them: {extra}"
