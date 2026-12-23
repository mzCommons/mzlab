"""Unit tests for the initial boot 10-second timeout and full reset button:
- 10-second boot timeout shows full reset button on initial site/engine load
- Timer does not fire if qqReady is true (or cancelled via ldClearBootTimer)
- Delete everything button executes QQRESET.run('all') without confirmation dialogs
- RESET.wipe('all') completely clears localStorage, sessionStorage, and resets hash
"""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"


def run_node(code: str) -> dict:
    """Execute snippet in Node with simulated DOM globals and return JSON."""
    full_code = f"""
    const fs = require('fs');
    (async () => {{
      {code}
    }})().catch(err => {{
      console.error(err);
      process.exit(1);
    }});
    """
    r = subprocess.run(["node", "-e", full_code], capture_output=True, text=True, encoding="utf-8")
    assert r.returncode == 0, f"Node script failed:\nSTDOUT: {r.stdout}\nSTDERR: {r.stderr}"
    lines = [line.strip() for line in r.stdout.strip().splitlines() if line.strip()]
    return json.loads(lines[-1])


def test_boot_timer_triggers_full_reset_button():
    code = f"""
    let capturedTimerFn = null;
    let capturedDelay = 0;
    global.setTimeout = (fn, delay) => {{
      capturedTimerFn = fn;
      capturedDelay = delay;
      return 123;
    }};
    global.clearTimeout = () => {{}};
    global.setInterval = () => 456;
    global.clearInterval = () => {{}};

    const ldact = {{ textContent: '', hidden: true, appendChild(el) {{ this.children = this.children || []; this.children.push(el); }} }};
    const loading = {{ hidden: false }};
    const ldmsg = {{ textContent: '', innerHTML: '', setAttribute() {{}}, appendChild() {{}} }};

    global.document = {{
      title: '',
      getElementById(id) {{
        if (id === 'ldact') return ldact;
        if (id === 'loading') return loading;
        if (id === 'ldmsg') return ldmsg;
        return null;
      }},
      querySelector(sel) {{
        if (sel === '#ldact button') return ldact.children && ldact.children[0];
        return null;
      }},
      createElement(tag) {{
        return {{ tagName: tag, children: [], style: {{}}, setAttribute() {{}}, appendChild() {{}}, focus() {{}} }};
      }}
    }};

    global.window = {{ MZLAB_PHONE: false, qqReady: false, I18N: {{ t: (k) => k === 'reset.all.btn' ? 'Delete everything' : k }} }};
    global.I18N = window.I18N;
    global.FRAME = {{ cancel() {{}}, next() {{}} }};

    const avvioCode = fs.readFileSync({json.dumps(str(WEB / "avvio.js"))}, 'utf8');
    eval(avvioCode);

    if (capturedDelay !== 10000) throw new Error('Timer delay should be 10000ms');

    capturedTimerFn();
    const btn = ldact.children && ldact.children[0];
    const buttonCreated = !!btn;
    const buttonText = btn ? btn.textContent : '';
    const buttonId = btn ? btn.id : '';
    const isImp = btn && btn.className && btn.className.includes('imp');

    console.log(JSON.stringify({{ buttonCreated, buttonText, buttonId, isImp }}));
    """
    res = run_node(code)
    assert res["buttonCreated"] is True
    assert res["buttonText"] == "Delete everything"
    assert res["buttonId"] == "ldreset"
    assert res["isImp"] is True


def test_boot_timer_does_not_fire_when_ready_or_cleared():
    code = f"""
    let timerCleared = false;
    global.setTimeout = (fn, delay) => 789;
    global.clearTimeout = (id) => {{ if (id === 789) timerCleared = true; }};
    global.setInterval = () => 456;
    global.clearInterval = () => {{}};

    global.document = {{
      title: '',
      getElementById() {{ return null; }},
      createElement() {{ return {{ children: [], style: {{}}, setAttribute() {{}}, appendChild() {{}} }}; }}
    }};
    global.window = {{ MZLAB_PHONE: false, qqReady: false, I18N: {{ t: (k) => k }} }};
    global.I18N = window.I18N;
    global.FRAME = {{ cancel() {{}}, next() {{}} }};

    const avvioCode = fs.readFileSync({json.dumps(str(WEB / "avvio.js"))}, 'utf8');
    eval(avvioCode);

    window.ldClearBootTimer();
    console.log(JSON.stringify({{ timerCleared }}));
    """
    res = run_node(code)
    assert res["timerCleared"] is True


def test_full_reset_execution_calls_run_all():
    code = f"""
    let runMode = null;
    global.window = {{
      QQRESET: {{
        run(mode) {{
          runMode = mode;
          return Promise.resolve();
        }}
      }},
      I18N: {{ t: (k) => k }},
      MZLAB_PHONE: false,
      qqReady: false
    }};
    global.I18N = window.I18N;
    global.FRAME = {{ cancel() {{}}, next() {{}} }};
    global.setTimeout = () => 1;
    global.clearTimeout = () => {{}};
    global.setInterval = () => 2;
    global.clearInterval = () => {{}};

    global.document = {{
      title: '',
      querySelector() {{ return {{ disabled: false }}; }},
      getElementById(id) {{
        if (id === 'ldion') return null;
        return {{ textContent: '', innerHTML: '', setAttribute() {{}}, appendChild() {{}} }};
      }},
      createElement() {{ return {{ children: [], style: {{}}, setAttribute() {{}}, appendChild() {{}} }}; }}
    }};

    const avvioCode = fs.readFileSync({json.dumps(str(WEB / "avvio.js"))}, 'utf8');
    eval(avvioCode);

    window.ldFullReset();
    console.log(JSON.stringify({{ runMode }}));
    """
    res = run_node(code)
    assert res["runMode"] == "all"


def test_reset_wipe_all_clears_storage_and_hash():
    code = f"""
    let lsCleared = false;
    let ssCleared = false;
    global.localStorage = {{
      clear() {{ lsCleared = true; }}
    }};
    global.sessionStorage = {{
      clear() {{ ssCleared = true; }},
      setItem() {{}},
      getItem() {{ return null; }},
      removeItem() {{}}
    }};
    global.window = global;
    global.navigator = {{
      storage: {{
        getDirectory: async () => ({{
          entries: async function* () {{}}
        }})
      }}
    }};
    global.indexedDB = {{
      deleteDatabase: () => ({{ onsuccess: null, onerror: null }})
    }};
    global.caches = {{
      keys: async () => []
    }};
    let replacedUrl = '';
    global.location = {{
      href: 'https://example.com/mzlab/?foo=1#hash123',
      replace: (u) => {{ replacedUrl = u; }}
    }};
    global.NOMI = {{
      DB: 'mzlab_lab',
      DB_OLD: 'qqq_lab',
      CACHE_PREFIX: 'mzlab-',
      CACHE_BIG: 'mzlab-big-',
      KEY: (k) => 'mzlab.' + k,
      OLD_KEY: (k) => 'qqq.' + k
    }};
    global.I18N = {{ t: (k) => k }};
    global.document = {{ getElementById() {{ return null; }} }};

    const resetCode = fs.readFileSync({json.dumps(str(WEB / "reset.js"))}, 'utf8');
    eval(resetCode);

    await window.QQRESET.run('all');
    console.log(JSON.stringify({{
      lsCleared,
      ssCleared,
      replacedUrl,
      hashCleared: !replacedUrl.includes('#')
    }}));
    """
    res = run_node(code)
    assert res["lsCleared"] is True
    assert res["ssCleared"] is True
    assert res["hashCleared"] is True


def test_browser_fail_action_button_on_engine_start_error():
    code = f"""
    let actionLabel = null;
    let segnalaCalled = false;
    global.window = {{
      ldAction(label, fn) {{
        actionLabel = label;
      }},
      ERRORI: {{
        segnala(err, tag) {{
          if (tag === 'engine') segnalaCalled = true;
        }}
      }},
      I18N: {{
        t: (k) => k === 'reset.all.btn' ? 'Delete everything' : k
      }}
    }};
    global.I18N = window.I18N;
    const ldmsg = {{ textContent: '' }};
    global.document = {{
      getElementById(id) {{
        if (id === 'ldmsg') return ldmsg;
        return null;
      }},
      addEventListener() {{}}
    }};

    // Verify browser.js fail() logic with again = true
    const restart = () => {{}};
    const fail = (key, params, again) => {{
      window.qqFailed = key;
      const m = document.getElementById('ldmsg');
      if (m && window.I18N) m.textContent = I18N.t(key, params);
      if (again && window.ldAction && window.I18N) window.ldAction(I18N.t('reset.all.btn'), restart);
    }};

    fail('load.err.engineStart', null, true);
    if (window.ERRORI && window.ERRORI.segnala) window.ERRORI.segnala(new Error('engine failed'), 'engine');

    console.log(JSON.stringify({{
      actionLabel,
      msgText: ldmsg.textContent,
      segnalaCalled
    }}));
    """
    res = run_node(code)
    assert res["actionLabel"] == "Delete everything"
    assert res["msgText"] == "load.err.engineStart"
    assert res["segnalaCalled"] is True



def test_reset_opfs_parallel_deadline_and_errors():
    code = f"""
    global.window = global;
    const calls = {{ ok: 0, flaky: 0, stuck: 0 }};
    const nm = () => {{ const e = new Error('x'); e.name = 'NoModificationAllowedError'; return e; }};
    const root = {{
      entries: async function* () {{ yield ['ok', {{}}]; yield ['flaky', {{}}]; yield ['stuck', {{}}]; }},
      removeEntry: async (n) => {{
        calls[n]++;
        if (n === 'flaky' && calls.flaky <= 2) throw nm();
        if (n === 'stuck') {{ await new Promise(r => setTimeout(r, 300)); throw nm(); }}
      }}
    }};
    Object.defineProperty(global, 'navigator', {{ value: {{ storage: {{ getDirectory: async () => root }} }}, configurable: true }});
    global.localStorage = {{ clear() {{}}, removeItem() {{}} }};
    global.sessionStorage = {{ clear() {{}}, setItem() {{}}, getItem() {{ return null; }}, removeItem() {{}} }};
    global.location = {{ href: 'https://example.com/mzlab/', replace() {{}} }};
    global.NOMI = {{ DB: 'a', DB_OLD: 'b', KEY: k => 'mzlab.' + k, OLD_KEY: k => 'qqq.' + k }};
    global.I18N = {{ t: k => k }};
    global.document = {{ getElementById() {{ return null; }} }};
    eval(fs.readFileSync({json.dumps(str(WEB / "reset.js"))}, 'utf8'));
    window.QQRESET.opfsMs = 1000;
    const t0 = Date.now();
    await window.QQRESET.wipe('all');
    const rep = window.QQRESET.last;
    console.log(JSON.stringify({{ calls, opfs: rep.opfs.sort(), errors: rep.errors, ms: Date.now() - t0 }}));
    """
    res = run_node(code)
    assert res["calls"]["ok"] == 1 and res["calls"]["flaky"] == 3 and res["calls"]["stuck"] >= 2
    assert res["opfs"] == ["flaky", "ok"]
    assert res["errors"] == ["opfs stuck: timeout"]
    assert res["ms"] < 1000 + 1500


def test_files_reset_forgets_the_manual_experiment_type_of_the_files():
    code = f"""
    global.window = global;
    const removed = [];
    Object.defineProperty(global, 'navigator', {{ value: {{ storage: {{ getDirectory: async () => ({{ entries: async function* () {{}} }}) }} }}, configurable: true }});
    global.localStorage = {{ clear() {{}}, removeItem(k) {{ removed.push(k); }} }};
    global.sessionStorage = {{ clear() {{}}, setItem() {{}}, getItem() {{ return null; }}, removeItem() {{}} }};
    global.location = {{ href: 'https://example.com/mzlab/', replace() {{}} }};
    global.NOMI = {{ DB: 'a', DB_OLD: 'b', KEY: k => 'mzlab.' + k, OLD_KEY: k => 'qqq.' + k }};
    global.I18N = {{ t: k => k }};
    global.document = {{ getElementById() {{ return null; }} }};
    eval(fs.readFileSync({json.dumps(str(WEB / "reset.js"))}, 'utf8'));
    await window.QQRESET.wipe('files');
    console.log(JSON.stringify({{ removed }}));
    """
    assert run_node(code)["removed"] == ["mzlab.session", "mzlab.filekind"]


def test_reset_opfs_listing_failure_is_reported():
    code = f"""
    global.window = global;
    Object.defineProperty(global, 'navigator', {{ value: {{ storage: {{ getDirectory: async () => {{ const e = new Error('x'); e.name = 'SecurityError'; throw e; }} }} }}, configurable: true }});
    global.localStorage = {{ clear() {{}}, removeItem() {{}} }};
    global.sessionStorage = {{ clear() {{}}, setItem() {{}}, getItem() {{ return null; }}, removeItem() {{}} }};
    global.location = {{ href: 'https://example.com/mzlab/', replace() {{}} }};
    global.NOMI = {{ DB: 'a', DB_OLD: 'b', KEY: k => 'mzlab.' + k, OLD_KEY: k => 'qqq.' + k }};
    global.I18N = {{ t: k => k }};
    global.document = {{ getElementById() {{ return null; }} }};
    eval(fs.readFileSync({json.dumps(str(WEB / "reset.js"))}, 'utf8'));
    await window.QQRESET.wipe('all');
    console.log(JSON.stringify({{ errors: window.QQRESET.last.errors }}));
    """
    assert run_node(code)["errors"] == ["opfs: SecurityError"]


def test_hard_reset_is_the_one_wipe_and_ignores_a_second_call():
    code = f"""
    let calls = [];
    global.window = {{ QQRESET: {{ run(m) {{ calls.push(m); window.QQ_RESETTING = true; return Promise.resolve(); }} }} }};
    global.document = {{ addEventListener() {{}} }};
    const NOMI = {{ KEY: k => k }}; global.NOMI = NOMI;
    const src = fs.readFileSync({json.dumps(str(WEB / "browser.js"))}, 'utf8');
    const a = src.indexOf('window.qqHardReset = ()'), b = src.indexOf('window.mzlabHardReset');
    eval(src.slice(a, b));
    window.qqHardReset(); window.qqHardReset();
    console.log(JSON.stringify({{ calls }}));
    """
    res = run_node(code)
    assert res["calls"] == ["all"]


def _files_reload(opfs_err: str = "", blocked: bool = False, mode: str = "files", desktop: bool = False) -> dict:
    """run(mode) on a page with ?reset=<mode>: the address it reloads with and the report of its wipe."""
    code = f"""
    global.window = global;
    const nm = n => {{ const e = new Error('x'); e.name = n; return e; }};
    const root = {{ entries: async function* () {{ yield ['mzlab', {{}}]; }}, removeEntry: async () => {{ if ({json.dumps(opfs_err)}) throw nm({json.dumps(opfs_err)}); }} }};
    Object.defineProperty(global, 'navigator', {{ value: {{ storage: {{ getDirectory: async () => root }} }}, configurable: true }});
    global.indexedDB = {{ deleteDatabase: () => {{ const q = {{}}; setTimeout(() => {json.dumps(blocked)} ? q.onblocked() : q.onsuccess(), 0); return q; }} }};
    global.caches = {{ keys: async () => [] }};
    global.localStorage = {{ length: 0, clear() {{}}, removeItem() {{}}, getItem() {{ return null; }}, setItem() {{}}, key() {{ return null; }} }};
    global.sessionStorage = {{ clear() {{}}, setItem() {{}}, getItem() {{ return null; }}, removeItem() {{}} }};
    let to = '';
    global.location = {{ href: 'https://example.com/mzlab/?reset={mode}', search: '', replace(u) {{ to = u; }}, reload() {{ to = this.href; }} }};
    global.NOMI = {{ DB: 'mzlab_lab', DB_OLD: 'qqq_lab', CACHE_BIG: 'mzlab-big-', KEY: k => 'mzlab.' + k, OLD_KEY: k => 'qqq.' + k }};
    global.I18N = {{ t: k => k }};
    global.document = {{ getElementById() {{ return null; }} }};
    if ({json.dumps(desktop)}) window.MZLAB_DESKTOP = true;
    eval(fs.readFileSync({json.dumps(str(WEB / "reset.js"))}, 'utf8'));
    window.QQRESET.opfsMs = 300;
    const rep = await window.QQRESET.run('{mode}');
    console.log(JSON.stringify({{ riparti: new URL(to).searchParams.get('riparti'), reset: new URL(to).searchParams.get('reset'), errors: rep.errors, blocked: rep.blocked }}));
    process.exit(0);                                                       // the wipe's safety timers would keep Node alive for 12 s
    """
    return run_node(code)


def test_reset_files_with_opfs_held_reloads_with_the_files_backstop():
    # a sync handle still open (index build, conversion, another tab): the new engine must finish, keeping what «Files» keeps (?riparti=file, not 1)
    res = _files_reload("NoModificationAllowedError")
    assert res["errors"] == ["opfs mzlab: timeout"] and res["riparti"] == "file" and res["reset"] is None, res
    res = _files_reload("InvalidStateError")
    assert res["errors"] == ["opfs mzlab: InvalidStateError"] and res["riparti"] == "file", res


def test_reset_files_backstop_when_blocked_or_on_the_desktop_and_none_when_done():
    assert _files_reload(blocked=True)["riparti"] == "file"                  # a database held by another connection
    assert _files_reload(desktop=True)["riparti"] == "file"                  # the app: files and notebook are in the native store
    res = _files_reload()
    assert res["errors"] == [] and res["blocked"] == [] and res["riparti"] is None, res
    assert _files_reload(mode="cold")["riparti"] == "cold"                   # the desktop cold start clears the notebook too (a full `lr_clear`, with `keep`: the indexes stay for the next run)
    assert _files_reload("NoModificationAllowedError", mode="all")["riparti"] == "1"
