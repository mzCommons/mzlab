"""Page scripts that fetch a site .wasm (static/wasm/, wasm-feat/, wasm-lettori/) must say what the desktop app does instead (APP-ENGINE-WASM-GAP).

The app ships the page of the site without those folders (desktop.yml builds only wasm-lib/), so a script that loads one silently loses its
function there. A script passes when it has a `MZLAB_DESKTOP` branch or is in ALLOWED with the reason it is never needed in the app.
Survey: docs/agenti/rust-desktop.md, section "Site modules in the app"."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab/web"
LOADS = re.compile(r"""["'/.]wasm(-feat|-lettori)?/|featManifest\(""")
# Never read (CLAUDE.md): vendored or generated.
SKIP = {"elements.js"}

ALLOWED = {
    "rust-worker.js": "the site engine worker; the app replaces it with desktop-worker.js (prepare.py)",
    "una-passata.js": "imported only by rust-worker.js",
    "idx-worker.js": "index builder of the site engine; the app builds indexes natively",
    "idx-aiuto.js": "helper of idx-worker.js",
    "impronta-worker.js": "imported only through rust-worker.js",
    "rust-bridge.js": "supervisor of the engine worker; in the app the worker is native and answers ready, the .wasm compile is unused",
    "browser.js": "preload hint of the engine .wasm; a miss in the app costs one 404, the engine is native",
    "pepsearch-worker.js": "started only by rust-pepsearch.js, a part of the engine worker of the site; the app answers with rpc_pepsearch.rs",
    "peaks-worker.js": "qualita.js sends the same operations to rpc op peaks in the app (peaks-kernel.js)",
    "esporta-dati-worker.js": "esporta-dati.js sends zip/unzip to the native routes in the app; the worker keeps only op opfs there",
    "normative-importa.js": "libreria-normative.js uses the normative/* routes of the app",
    "feat-manifesto.js": "helper; every caller branches on MZLAB_DESKTOP",
    "draw-kit.js": "helper; disegno-verifica.js and disegno-frammenti.js branch on MZLAB_DESKTOP",
    "carica-modulo.js": "readers modules (LETTORI_MOD); the app opens vendor files with its native readers",
    "sw.js": "the service worker of the site; the app has no service worker and its files are local",
    "sw-packs.js": "part of the service worker of the site (decoder of the packs); the app has no service worker and its files are local",
}


def scripts():
    for p in sorted(WEB.glob("*.js")):
        if p.name in SKIP:
            continue
        text = p.read_text(encoding="utf-8")
        if LOADS.search(text):
            yield p.name, text


def test_every_script_that_loads_a_site_wasm_has_an_app_branch_or_a_reason():
    missing = [n for n, t in scripts() if "MZLAB_DESKTOP" not in t and n not in ALLOWED]
    assert not missing, f"no MZLAB_DESKTOP branch and no reason in ALLOWED: {missing}"


def test_every_allowed_script_still_loads_a_site_wasm():
    loading = {n for n, _ in scripts()}
    stale = sorted(set(ALLOWED) - loading)
    assert not stale, f"ALLOWED entries that no longer load a site .wasm: {stale}"


def test_the_export_worker_does_not_need_the_engine_for_opfs():
    # a static import of the engine would fail the whole worker in the app, op "opfs" included
    text = (WEB / "esporta-dati-worker.js").read_text(encoding="utf-8")
    assert not re.search(r"^import [^;]*wasm/mzlab_wasm", text, re.M)


def test_the_app_branches_name_existing_native_routes():
    rpc = (ROOT / "crates/mzlab-desktop/src/rpc_lr.rs").read_text(encoding="utf-8")
    proto = (ROOT / "crates/mzlab-desktop/src/protocol.rs").read_text(encoding="utf-8")
    for op in ("peaks", "msncomplete", "fragatoms"):
        assert f'"{op}" =>' in rpc
    assert '"zip" | "unzip" =>' in proto
