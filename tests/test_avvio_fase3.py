"""Phase 3 of the progressive start: a failed engine start shows a banner (role=alert) and leaves the page usable.
Node with a fake DOM: banner text == AVVIO.errore, «Copy details» without file names, «Delete everything», restoring box removed,
a real message with a full stop is not taken for a catalog key, a failure that happened before the module loaded is replayed."""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"

DOM = """
function makeEl(id) {
  let text = '', children = [], attrs = {};
  const el = { id, hidden: false, onclick: null, type: '', className: '', disabled: false,
    get textContent() { return text + children.map(c => c.textContent).join(''); },
    set textContent(v) { text = v; children = []; },
    appendChild(c) { children.push(c); reg[c.id] = c; },
    setAttribute(k, v) { attrs[k] = v; }, getAttribute(k) { return attrs[k]; },
    get children() { return children; } };
  return el;
}
const reg = {};
['opening', 'wdata', 'v-data', 'opn-msg', 'avvio-fase', 'avvio-drop-info'].forEach(i => { reg[i] = makeEl(i); });
reg['opening'].hidden = false; const cl = set => ({ add: c => set.add(c), remove: c => set.delete(c), contains: c => set.has(c) }); reg['opening'].classList = cl(new Set(['restoring'])); reg['wdata'].hidden = true; reg['v-data'].classList = cl(new Set(['opn']));
const body = makeEl('body'); body.insertBefore = (el) => { reg[el.id] = el; body.kids = (body.kids || 0) + 1; };
global.document = { body, readyState: 'complete', addEventListener() {}, getElementById: id => reg[id] || null, createElement: () => makeEl('') };
global.window = global;
Object.defineProperty(global, 'navigator', { value: { userAgent: 'test-agent', clipboard: { writeText: async t => { global.copied = t; } } }, configurable: true });
global.I18N = { t: (k) => ({ 'load.err.engineStart': 'Cannot start the engine', 'load.fail.copy': 'Copy details', 'reset.all.btn': 'Delete everything' })[k] || k };
"""


def run_node(code: str) -> dict:
    full = f"(async () => {{ {code} }})().catch(e => {{ console.error(e); process.exit(1); }});"
    r = subprocess.run(["node", "-e", full], capture_output=True, text=True, encoding="utf-8")
    assert r.returncode == 0, f"Node failed:\n{r.stdout}\n{r.stderr}"
    return json.loads([ln for ln in r.stdout.strip().splitlines() if ln.strip()][-1])


def test_banner_alert_same_text_as_error_and_restoring_box_removed():
    res = run_node(f"""
    {DOM}
    const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
    AVVIO._resetTest('pending');
    const pA = AVVIO.pronto();
    AVVIO.segnaFallito({{ key: 'load.err.engineStart' }});
    AVVIO.segnaFallito({{ key: 'other.key' }});   // a second failure is ignored: one banner, one message
    const b = reg['avvio-errore'];
    console.log(JSON.stringify({{ role: b.getAttribute('role'), msg: reg['avvio-errore-msg'].textContent, errore: AVVIO.errore,
      shown: body.kids, copia: reg['avvio-copia'].textContent, reset: reg['avvio-reset'].textContent,
      openingHidden: reg['opening'].hidden, wdataHidden: reg['wdata'].hidden, faseHidden: reg['avvio-fase'].hidden,
      waiting: await pA, after: await AVVIO.pronto() }}));
    """)
    assert res["role"] == "alert"
    assert res["msg"] == res["errore"] == "Cannot start the engine"
    assert res["shown"] == 1
    assert res["copia"] == "Copy details" and res["reset"] == "Delete everything"
    assert res["openingHidden"] is True and res["wdataHidden"] is False and res["faseHidden"] is True
    assert res["waiting"] is False and res["after"] is False


def test_a_browser_too_old_is_not_offered_to_delete_the_saved_work():
    """The message and «Copy details» stay; a module that did not load in a good browser keeps the button."""
    def reset(key, engine):
        return run_node(f"""
        {DOM}
        global.CAPACITA = {{ stato: () => '{engine}' }};
        const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
        AVVIO._resetTest('pending');
        AVVIO.segnaFallito({{ key: '{key}' }});
        console.log(JSON.stringify({{ msg: !!reg['avvio-errore-msg'].textContent, copy: !!reg['avvio-copia'], reset: !!reg['avvio-reset'] }}));
        """)
    off = {"msg": True, "copy": True, "reset": False}
    assert reset("load.err.oldBrowser", "si") == off
    assert reset("load.err.engineMissing", "no") == off
    assert reset("load.err.engineMissing", "si") == {**off, "reset": True}
    assert reset("load.err.engineStart", "si") == {**off, "reset": True}


def test_copy_details_has_no_paths_or_file_names_and_reset_runs():
    res = run_node(f"""
    {DOM}
    global.MZLAB_LR_ERR = 'cannot open /Users/anna/Documents/campione_riservato.mzML: boom';
    let hard = 0; global.qqHardReset = () => {{ hard++; }};
    const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
    AVVIO._resetTest('pending');
    AVVIO.segnaFallito({{ key: 'load.err.engineStart' }});
    await reg['avvio-copia'].onclick();
    reg['avvio-reset'].onclick();
    console.log(JSON.stringify({{ copied: global.copied, hard, resetDisabled: reg['avvio-reset'].disabled }}));
    """)
    assert "engine:" in res["copied"] and "load.err.engineStart" in res["copied"]
    assert "/Users" not in res["copied"] and "anna" not in res["copied"] and "campione_riservato" not in res["copied"]
    assert res["hard"] == 1 and res["resetDisabled"] is True


def test_real_message_with_full_stop_is_not_a_key_and_unknown_key_is_generic():
    res = run_node(f"""
    {DOM}
    const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
    AVVIO._resetTest('pending');
    AVVIO.segnaFallito('Worker did not start. Reload the page.');
    const real = AVVIO.errore;
    AVVIO._resetTest('pending');
    AVVIO.segnaFallito({{ key: 'load.err.notInCatalog' }});
    const unknown = AVVIO.errore;
    AVVIO._resetTest('pending');
    global.I18N = null;
    AVVIO.segnaFallito('load.err.engineStart');
    console.log(JSON.stringify({{ real, unknown, noCatalog: AVVIO.errore }}));
    """)
    assert res["real"] == "Worker did not start. Reload the page."
    assert res["unknown"] == res["noCatalog"] == "Calculation engine startup failed"


def test_failure_before_the_module_loaded_is_replayed():
    res = run_node(f"""
    {DOM}
    global.MZLAB_BROWSER = true; global.qqFailInfo = {{ key: 'load.err.engineStart' }};
    const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
    console.log(JSON.stringify({{ stato: AVVIO.stato, msg: reg['avvio-errore-msg'] && reg['avvio-errore-msg'].textContent }}));
    """)
    assert res["stato"] == "failed" and res["msg"] == "Cannot start the engine"


def test_reset_in_progress_writes_no_session_marker_or_row():
    code = f"""
    {DOM}
    const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
    const store = {{}};
    global.window.localStorage = {{
      getItem: k => store[k] || null,
      setItem: (k, v) => {{ store[k] = String(v); }},
      removeItem: k => {{ delete store[k]; }}
    }};
    global.window.QQ_RESETTING = true;
    AVVIO.segnaSessione(true);
    AVVIO.segnaRiga({{ a: [1], f: 'x', fw: 100, s: '200px' }});
    const during = Object.keys(store);
    global.window.QQ_RESETTING = false;
    AVVIO.segnaSessione(true);
    console.log(JSON.stringify({{ during, after: Object.keys(store) }}));
    """
    res = run_node(code)
    assert res["during"] == [], "a reset in progress: pagehide writes nothing back"
    assert res["after"] != [], "outside a reset the marker is written as before"


def test_pagehide_row_memory_is_skipped_during_a_reset():
    code = f"""
    {DOM}
    const handlers = {{}};
    global.addEventListener = (t, f) => {{ handlers[t] = f; }};
    const store = {{ 'mzlab.session': '1', 'mzlab.session.row': 'old' }};
    global.localStorage = {{ getItem: k => (k in store ? store[k] : null), setItem: (k, v) => {{ store[k] = String(v); }}, removeItem: k => {{ delete store[k]; }} }};
    reg['v-data'].hidden = false;
    const sel = makeEl('fsel'); sel.style = {{ cssText: '', width: '' }}; sel.selectedOptions = []; sel.getBoundingClientRect = () => ({{ width: 100 }}); reg['fsel'] = sel;
    document.documentElement = {{ style: {{ setProperty() {{}}, getPropertyValue: () => '240px' }} }};
    const AVVIO = require('{(WEB / "avvio-progressivo.js").as_posix()}');
    global.QQ_RESETTING = true;
    handlers.pagehide();
    const during = store['mzlab.session.row'];
    global.QQ_RESETTING = false;
    handlers.pagehide();
    console.log(JSON.stringify({{ during, after: store['mzlab.session.row'] || null }}));
    """
    res = run_node(code)
    assert res["during"] == "old", "pagehide of a reset leaves the stored row alone"
    assert res["after"] != "old", "outside a reset the row is updated or forgotten as before"
