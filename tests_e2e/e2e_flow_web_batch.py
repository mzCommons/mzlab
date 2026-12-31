"""Flow batch in this browser (flow/lazy/flow-web-batch.js, `F.batch`): over the five demo full-scan files opened in Data the browser writes the batch.json (`flowbatch/1`) and the CSV that
`mzlab-cli flow batch` writes, byte for byte, with no Flow page open; `preflight` before Start has the bytes of `--dry-run` and an estimate of the largest detection; the same batch again is taken from OPFS; high-resolution files get their own preset; an
index that cannot be read leaves its group `partial` with the CSV of the other files, and Retry does only what is missing; Cancel leaves the group `stopped`, no job running, and the next start ends it.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_web_batch.py"""
import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

NAMES = ["FullScan_t%02d.mzML" % t for t in (0, 5, 10, 15, 30)]
tmp = Path(tempfile.mkdtemp(prefix="flow_web_batch_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from cli_cmd import cli_command      # the release binary tools/verifica.py built once
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
data = tmp / "data"; data.mkdir()
for n in NAMES: shutil.copy2(ROOT / "mzlab" / "web" / "esempi" / ("FullScan-%dmin.mzML" % int(n[10:12])), data / n)

# two high-resolution files, opened alone in a page of their own (a mixed pick opens one resolution)
HR = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
for n in HR: shutil.copy2(ROOT / "mzlab" / "web" / "esempi" / n, data / n)

def cancel_pairs(browser):
    """Isolate the browser scheduler between the finished groups and the report."""
    page = browser.new_page()
    page.route("http://localhost/", lambda route: route.fulfill(content_type="text/html", body="<title>Pairing</title>"))
    page.goto("http://localhost/")
    page.evaluate("""() => {
      window.QTOOLS = {flowBoot: async () => ({lists: []})};
      window.FLOW = {registry: () => ({steps: []}), live: {change() {}}, liveJobs: {guard: run => run()}};
    }""")
    page.add_script_tag(path=str(ROOT / "flow/lazy/flow-web-batch.js"))
    for completed in (0, 1):
        stopped, resumed = page.evaluate("""async completed => {
          const jobs = ["first", "second"].map(id => ({pos: id+"+", neg: id+"-", csv: id+".csv", doc: id+".pair.json"}));
          let started, failures, stop = true;
          const files = new Map(), saved = async () => new TextDecoder().decode(await FLOW.batch.read("batch.json"));
          const pool = {limit: 1, fs: {read: async path => files.get(path) || new Uint8Array(), write: async (path, data) => files.set(path, data)},
            ident: async (_, op, args) => {
              started.push(args.posName);
              if (stop && started.length === completed) FLOW.batch.cancel();
              return JSON.stringify({csv: "paired"});
            }};
          FLOW.runners = {web: {kit: {getPool: async () => pool}}};
          FLOW.planWasm = {batch: async () => {
            started = []; failures = [];
            return {
              groups: () => 0,
              twins() {
                if (stop && !completed) FLOW.batch.cancel();
                return JSON.stringify(jobs);
              },
              twins_failed: (path, key) => failures.push([path, key]),
              document: (_, workers, paths) => JSON.stringify({started, failures, paths}),
              free() {}
            };
          }};
          const stopped = await FLOW.batch.start({files: []});
          if (await saved() !== stopped.json) throw Error("Saved report does not describe the stopped pairs");
          stop = false;
          const resumed = await FLOW.batch.retry();
          if (await saved() !== resumed.json) throw Error("Retry left a stale cancellation report");
          return [stopped.doc, resumed.doc];
        }""", completed)
        names = ["first", "second"]
        paths = [n + ext for n in names for ext in (".csv", ".pair.json")]
        assert stopped["started"] == [n + "+" for n in names[:completed]]
        assert stopped["paths"] == "\n".join(paths[:2 * completed])
        assert stopped["failures"] == [[n + ".csv", "err.flow.cancelled"] for n in names[completed:]], stopped
        assert resumed == {"started": ["first+", "second+"], "failures": [], "paths": "\n".join(paths)}
    page.close()


def native(out, room, names, *extra, low=False):
    a = [*cli_command(), "flow", "batch", "--json", "--budget-mb", repr(room["mb"]), "--workers", str(room["workers"]), *extra, *(["--out", str(tmp / out)] if out else []), *[str(data / n) for n in names]]
    r = subprocess.run(a, cwd=ROOT, capture_output=True, encoding="utf-8")
    if low: assert r.returncode == 1; return (tmp / out / "batch.json").read_text(encoding="utf-8")
    assert r.returncode == 0, (r.returncode, r.stdout[:300], r.stderr[-600:])
    return r.stdout

def same(got, want):
    at = next((i for i, (x, y) in enumerate(zip(got, want)) if x != y), min(len(got), len(want)))
    assert got == want, ("first difference at", at, len(got), len(want), got[max(0, at - 120):at + 120], want[max(0, at - 120):at + 120])

# what a batch answers, with the events of its steps; `how` is `retry`, a molecule of the TP option or nothing
START = """async ([names, how]) => {
  const B = FLOW.batch, ev = [];
  try {
    const o = { onEvent: e => ev.push([e.group, e.passo, e.stato, e.parte, e.modo]) };
    const tp = how && how !== 'retry' ? { tp: { query: how, candidates: [], adduct: '', max: 0, confirmed: false } } : {};
    const r = how === 'retry' ? await B.retry(o) : await B.start({ ...await B.fromData(names), ...tp }, o);
    return { samples: r.groups.map(g => g.samples), json: r.json, doc: r.doc, ev, files: Object.fromEntries(r.groups.flatMap(g => g.files.map(f => [f.name, f.text]))), running: B.running() };
  } catch (e) { return { err: { key: e.key, params: e.params, msg: String(e && e.stack || e) }, ev }; }
}"""
READ = """async p => { let d = await navigator.storage.getDirectory(); const parts = p.split('/'), n = parts.pop(); for (const x of parts) d = await d.getDirectoryHandle(x); return (await (await d.getFileHandle(n)).getFile()).text(); }"""
# every file of the output folder of the batches, by its path in it; STRAY puts there what an earlier run could have left
FOLDER = """async () => {
  const out = [], walk = async (d, at) => { for await (const [n, h] of d.entries()) if (h.kind === 'file') out.push(at + n); else await walk(h, at + n + '/'); };
  let d = await navigator.storage.getDirectory(); for (const x of ['mzlab', 'flow', 'batch']) d = await d.getDirectoryHandle(x);
  await walk(d, ''); return out.sort(); }"""
STRAY = """async paths => { const p = await FLOW.runners.web.kit.getPool(); for (const x of paths) await p.fs.write('mzlab/flow/batch/' + x, new TextEncoder().encode('old')); }"""
ROOM = "async () => ({ mb: Number(MZLAB_RUST.budgetMb || (MZLAB_RUST.choice && MZLAB_RUST.choice.mb)) || 0, workers: (await FLOW.runners.web.kit.getPool()).limit })"
INDEXES = "async () => (await FLOW.runners.web.kit.listIdx()).map(f => f.name)"
CLEAR = """async () => { const m = await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab'); await m.removeEntry('flow', { recursive: true }).catch(() => {}); }"""
# one index loses its end (its header still reads) and gets it back
BREAK = """async n => { const f = (await FLOW.runners.web.kit.listIdx()).find(x => x.name === n), p = await FLOW.runners.web.kit.getPool(); window.__good = (await p.fs.read(f.path)).slice(); await p.fs.write(f.path, window.__good.slice(0, Math.floor(window.__good.length / 2))); }"""
MEND = """async n => { const f = (await FLOW.runners.web.kit.listIdx()).find(x => x.name === n), p = await FLOW.runners.web.kit.getPool(); await p.fs.write(f.path, window.__good); }"""
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        step("Cancel before or between polarity pairs records each skipped pair and retry restores both", lambda: cancel_pairs(b))
        def opened(names):
            """A page with a storage of its own and `names` open in Data, indexed."""
            pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")          # as Run.page of lib.py: the one reload of a first visit would cut a step short
            pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
            pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
            pg.set_input_files("#pick", [str(data / n) for n in names])
            pg.wait_for_function("(n) => typeof E !== 'undefined' && E.files && E.files.length >= n", arg=len(names), timeout=120000)
            pg.wait_for_function("window.QTOOLS", timeout=120000)
            # no Flow page is opened: the package alone, as the button of the bar asks for it
            pg.evaluate("async () => { await QTOOLS.ensure(); const { F } = await QTOOLS.flowBoot(QTOOLS.ctx); F.goLate(); await F.whenLate; }")
            lib.wait_for_js(pg, "async () => (await FLOW.runners.web.kit.listIdx()).length >= %d" % len(names), timeout=60000)
            return pg
        pg = opened(NAMES)
        room = pg.evaluate(ROOM)
        print("room of the page:", room, pg.evaluate(INDEXES))
        full = {}

        def before():
            r = pg.evaluate("async names => { const q = await FLOW.batch.fromData(names); return FLOW.batch.preflight(q); }", NAMES)
            same(r["json"], native("", room, NAMES, "--dry-run"))
            (g,) = r["groups"]
            assert g["files"] == len(NAMES) and g["align"] is None and g["budget_mb"] == room["mb"], g
            assert g["detect"] and g["detect"]["file"] in NAMES and g["detect"]["mb"] > 0 and g["detect"]["via"] != "refused" and g["high_mb"] > 0, g
        step("the estimate before Start has the bytes of `flow batch --dry-run`, with the largest detection", before)

        def whole():
            r = pg.evaluate(START, [NAMES, ""]); full.update(r); assert not r.get("err"), (r.get("err"), r["ev"][-6:])
            same(r["json"], native("full", room, NAMES))
            (g,) = r["doc"]["groups"]; assert g["state"] == "complete" and not r["running"], g
            csv = (tmp / "full" / g["group"] / "run" / "csv.csv").read_text()
            assert len(csv) > 100; same(r["files"]["csv.csv"], csv)
            same(pg.evaluate(READ, "mzlab/flow/batch/" + g["group"] + "/run/csv.csv"), csv)
            same(pg.evaluate(READ, "mzlab/flow/batch/batch.json"), r["json"])
            full["folder"] = pg.evaluate(FOLDER)
            cli = {f.relative_to(tmp / "full").as_posix() for f in (tmp / "full").rglob("*") if f.is_file()}
            assert len(full["folder"]) > 4 and set(full["folder"]) <= cli, (sorted(set(full["folder"]) - cli), sorted(cli))      # no name the CLI does not write
        step("batch.json and the CSV of the browser are the files of the native batch", whole)

        def again():
            g = full["doc"]["groups"][0]["group"]; pg.evaluate(STRAY, [g + "/run/det-gone.mzfeatf", g + "/parent.json", "gone/run/csv.csv", "gone/run/prov.json"])
            r = pg.evaluate(START, [NAMES, "retry"]); assert not r.get("err"), r.get("err")
            assert pg.evaluate(FOLDER) == full["folder"], (pg.evaluate(FOLDER), full["folder"])
            assert not [e for e in r["ev"] if e[1] == "det" and e[2] == "running" and e[4] != "reused"], r["ev"]
            same(r["json"], full["json"]); same(r["files"]["csv.csv"], full["files"]["csv.csv"])
        step("the same batch again is taken from OPFS, and its folder holds only its own files", again)

        def kept():
            """Two runs side by side: each keeps its results when another batch starts, and shares the steps that are the same."""
            csv = full["doc"]["groups"][0]["group"] + "/run/csv.csv"
            r = pg.evaluate("""async ([names, csv]) => {
              const B = FLOW.batch, q = await B.fromData(names), text = async p => new TextDecoder().decode(await B.read(p)), ev = [];
              const high = await B.start({ ...q, sets: ["det.min_height=100000"] }, { run: "high", label: "High", onEvent: e => ev.push([e.passo, e.stato]) });
              const same = await B.start(q, { run: "same", label: "Same" });
              const last = await text(csv), list = await B.runs(), bad = [];
              B.use("high"); const inHigh = [await text(csv), await text("batch.json") === high.json];
              B.use("same"); const inSame = [await text(csv), await text("batch.json") === same.json], det = same.groups[0].record && Object.values(JSON.parse(same.groups[0].record.prov).entity).map(e => e.label).find(l => /^det-.*mzfeatf$/.test(l));
              const signals = det ? (await B.read(csv.replace("csv.csv", det))).length : -1;
              await B.forget("same"); const after = [await text(csv), (await B.runs()).map(x => x.run)];
              for (const run of ["../x", "A", "a/b", "-a"]) await B.start(q, { run }).catch(e => bad.push(e.key));
              await B.forget("high");
              return { last, list, inHigh, inSame, signals, after, bad, end: await B.runs(), ev };
            }""", [NAMES, csv])
            want = full["files"]["csv.csv"]
            same(r["last"], want); same(r["inSame"][0], want); same(r["after"][0], want)
            assert r["inHigh"][0] != want and r["inHigh"][1] and r["inSame"][1] and r["signals"] > 0, (r["inHigh"][1], r["inSame"][1], r["signals"])
            assert [(x["run"], x["label"], x["done"]) for x in r["list"]] == [("high", "High", True), ("same", "Same", True)], r["list"]
            assert r["after"][1] == ["high"] and r["end"] == [] and r["bad"] == ["err.file.notAccepted"] * 4, (r["after"][1], r["end"], r["bad"])
        step("runs kept side by side stay when another batch starts, and one is deleted alone", kept)

        def partial():
            pg.evaluate(CLEAR); idx = next(n for n in pg.evaluate(INDEXES) if n.startswith("FullScan_t10"))
            pg.evaluate(BREAK, idx)
            try: r = pg.evaluate(START, [NAMES, ""])
            finally: pg.evaluate(MEND, idx)
            assert not r.get("err"), (r.get("err"), r["ev"][-6:])
            (g,) = r["doc"]["groups"]; st = {f["file"]: f["state"] for f in g["files"]}
            assert g["state"] == "partial" and st.pop("FullScan_t10.mzML") == "error" and set(st.values()) == {"done"}, g
            others = [n for n in NAMES if n != "FullScan_t10.mzML"]; native("others", room, others)
            assert sorted(s["file"] for s in json.loads(r["samples"][0])["samples"]) == sorted(others)
            same(r["files"]["csv.csv"], next((tmp / "others").glob("*/run/csv.csv")).read_text())
            r = pg.evaluate(START, [NAMES, "retry"]); assert not r.get("err"), r.get("err")
            same(r["json"], full["json"]); same(r["files"]["csv.csv"], full["files"]["csv.csv"])
        step("a file whose index cannot be read leaves the group partial with the table of the others; Retry gives the whole one", partial)

        def cancel():
            pg.evaluate(CLEAR)
            r = pg.evaluate("""async names => {
              const q = await FLOW.batch.fromData(names), kit = FLOW.runners.web.kit; let asked = false;
              const r = await FLOW.batch.start(q, { onEvent: e => { if (!asked && e.passo === 'det' && e.stato === 'running') { asked = true; FLOW.batch.cancel(); } } });
              return { doc: r.doc, asked, busy: kit.poolIfAny()._killBusy(), running: FLOW.batch.running() };
            }""", NAMES)
            (g,) = r["doc"]["groups"]
            assert r["asked"] and g["state"] == "stopped" and r["busy"] == 0 and not r["running"], r
            r = pg.evaluate(START, [NAMES, "retry"]); assert not r.get("err"), r.get("err")
            same(r["json"], full["json"])
        step("Cancel stops the group and leaves no job in the pool; the next start ends it", cancel)

        def refused():
            pg.evaluate(CLEAR); pg.evaluate("() => { MZLAB_RUST.budgetMb = 20; }")
            r = pg.evaluate(START, [NAMES, ""]); assert not r.get("err"), r.get("err")
            assert {f.get("error_key") for g in r["doc"]["groups"] for f in g["files"]} == {"error.memoryBudget"}, r["json"][:600]
            same(r["json"], native("low", dict(room, mb=20), NAMES, low=True))
        step("a budget too small for a detection ends in the refusal of the native batch, not in a crash", refused)

        def resolution():
            q = opened(HR); r = q.evaluate(START, [HR, ""]); assert not r.get("err"), (r.get("err"), r["ev"][-6:])
            (g,) = r["doc"]["groups"]; assert g["preset"] == "hrms" and g["state"] == "complete", g
            same(r["json"], native("hr", q.evaluate(ROOM), HR)); same(r["files"]["csv.csv"], next((tmp / "hr").glob("*/run/csv.csv")).read_text())
        step("high-resolution files get the high-resolution preset and the bytes of the native batch", resolution)

        def products():
            """The molecule is a formula that fits the strongest row of the first file, the one at time zero: found here, so no identity of an example file is written in the repository."""
            q = opened(HR); room = q.evaluate(ROOM)
            formula = q.evaluate("""async names => {
              const a = await import(new URL('molecules-archive.js', QTOOLS.ctx.base).href), r = await FLOW.batch.start(await FLOW.batch.fromData(names));
              const [head, ...rows] = r.groups[0].files.find(f => f.name === 'csv.csv').text.trim().split('\\n').map(l => l.split(',')), at = head.findIndex(h => /^"?mz"?$/.test(h.trim()));
              const first = head.findIndex(h => /:area"?$/.test(h.trim())); rows.sort((x, y) => y[first] - x[first]);      // the parent is in the first file, the one at time zero
              for (const row of rows) { const hit = +row[at] > 120 && (await a.search((row[at] - 1.00728).toFixed(4), 1, 4))[0]; if (hit && hit.formula) return hit.formula; }
              return null; }""", HR)
            assert formula, "a row of the table that a formula fits"
            r = q.evaluate("""async ([names, query]) => {
              await TPLAZY.load("flow-button.js", "flow-button-wait.js");
              const sample = QTOOLS.guided.wait.preview(FLOW), rendered = [];
              const stages = [], reads = [];
              const onStage = s => {
                stages.push(s);
                const bytes = s.read();
                reads.push(bytes);
                rendered.push(sample.stage({ ...s, read: () => bytes }).then(() => sample.host.querySelectorAll("td").length));
              };
              const r = await FLOW.batch.start({ ...await FLOW.batch.fromData(names), tp: { query, candidates: [] } }, { onStage });
              const path = 'mzlab/flow/batch/' + r.doc.groups[0].run + '/tpl.mzfeat', p = await FLOW.runners.web.kit.getPool();
              const table = await p.fs.exists(path) ? await p.fs.read(path) : null;
              const previews = await Promise.all(reads);
              const cells = await Promise.all(rendered);
              const late = sample.stage({ ...stages[0], read: async () => previews[0] });
              sample.clear();
              await late;
              if (!sample.host.hidden || sample.host.childElementCount || cells.some(n => !n || n > 20))
                throw Error("Invalid transient preview " + cells);
              return { json: r.json, doc: r.doc, table: table && Array.from(table),
                stages: stages.map(s => [s.group, s.stage]),
                expired: (await Promise.all(stages.map(s => s.read()))).every(v => v === null),
                identical: table && previews[1]?.length === table.length && table.every((v,i) => v === previews[1][i]) }; }""", [HR, formula])
            (g,) = r["doc"]["groups"]; assert g["state"] == "complete" and g["tp"]["status"] == "planned" and r["table"], (g, bool(r["table"]))
            assert r["stages"] == [[g["group"], "groups"], [g["group"], "products"]], r["stages"]
            assert r["expired"] and r.get("identical"), "temporary product preview must match the saved table and expire"
            same(r["json"], native("tp", room, HR, "--tp", formula))
            (tmp / "page.mzfeat").write_bytes(bytes(r["table"]))
            rows = [subprocess.run([*cli_command(), "table", "attrib", str(f), "--json"], cwd=ROOT, capture_output=True, encoding="utf-8", check=True).stdout for f in (tmp / "page.mzfeat", tmp / "tp" / g["run"] / "tpl.mzfeat")]
            same(*[json.dumps([[x["row_uid"], x["tp"]] for x in json.loads(t)["rows"]]) for t in rows])
            assert '"parent"' in rows[0]
        step("with a molecule the batch keeps the table of tp.link: the rows and the roles of the native batch", products)

        def absent():
            q = opened(HR); r = q.evaluate(START, [HR, "C10H12N2O2"]); assert not r.get("err"), (r.get("err"), r["ev"][-6:])
            (g,) = r["doc"]["groups"]; p = g.get("problem") or {}
            assert g["state"] == "partial" and p.get("error_key") == "err.flow.link.parent" and (p.get("params") or {}).get("mz"), g
            same(r["json"], native("absent", q.evaluate(ROOM), HR, "--tp", "C10H12N2O2", low=True))
            same(r["files"]["csv.csv"], next((tmp / "absent").glob("*/run/csv.csv")).read_text())
        step("a molecule absent from the files: the group is partial with its table, the bytes of the native batch", absent)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
