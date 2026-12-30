"""Pipeline of mzFinder in the browser (crates/mzlab-feat-wasm, TP_Mine/files/feat-worker.js): the pool of workers reads .mzidx files from OPFS, detects, aligns and builds
the graph of the proofs, and the bytes are the ones of the native engine (SHA-256). A worker that dies (killed from outside, or a trap of the .wasm) is replaced, the job
runs again and the page stays alive; the files written in OPFS have no `.part` left; the .wasm is the module `hr` of the site, inside its cap (tools/moduli/hr.toml).
No site is needed: a folder with the worker, the .wasm and the synthetic series is served by itself. Needs cargo, the wasm32 target, wasm-bindgen and numpy; the .wasm of site/static is used when built there."""
# covers: crates/, TP_Mine/files/feat-
import os, shutil, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, Steps
from feat_site import sh, build_wasm, serve

errs = []
step = Steps(show=True)

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("  ", ("wasm", "SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm")); sys.exit(0)
tmp = Path(tempfile.mkdtemp(prefix="feat_worker_"))

# the series, the native reference and the .wasm
data = tmp / "data"; data.mkdir()
sh(sys.executable, "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(data))
idx = sorted(p.name for p in data.glob("*.mzidx"))
shutil.copy(ROOT / "TP_Mine/data/regole_tp_3.json", data / "regole_tp_3.json")
nat = tmp / "nat"; nat.mkdir()
PARENT = ["--parent", "C21H32N2O2", "--rules", str(data / "regole_tp_3.json"), "--parent-mz", "345.253655", "--parent-rt", "1.0"]
native = dict(l.split(" ")[:2] for l in sh("cargo", "run", "--release", "-q", "-p", "mzlab-feat-wasm", "--example", "native", "--", str(nat), *[str(data / n) for n in idx], "--recipe", '{"polarity":1,"mode":"family"}', *PARENT).splitlines() if l.endswith(tuple("0123456789abcdef")) and " " in l and "hypotheses" not in l)
size = build_wasm(tmp)
srv, URL = serve(tmp)

BOOT = """async ([names, size]) => {
  const { createFeatPool } = await import("./feat-worker.js");
  const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle("idx", { create: true });
  for (const n of names) { const w = await (await dir.getFileHandle(n, { create: true })).createWritable(); await w.write(await (await fetch("data/" + n)).arrayBuffer()); await w.close(); }
  const sha = async b => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map(x => x.toString(16).padStart(2, "0")).join("");
  window.SHA = sha; window.NOTES = []; window.PROG = [];
  const w = (name) => { const u = new URL(name, location.href).href; return u; };
  window.POOL = createFeatPool({ workerUrl: w("feat-worker.js"), size,
    wasm: { feat: { jsUrl: w("hr/mzlab_feat_wasm.js"), wasmUrl: w("hr/mzlab_feat_wasm_bg.wasm") }, proofs: { jsUrl: w("hr/mzlab_feat_wasm.js"), wasmUrl: w("hr/mzlab_feat_wasm_bg.wasm") } },
    notify: (k, p) => window.NOTES.push(k), onProgress: p => window.PROG.push(p) });
  window.STORED = null;
  return true;
}"""
RECIPE = '{"polarity":1,"mode":"family"}'
DETECT = """async ([names, recipe]) => {
  const t0 = performance.now();
  const files = names.map(n => ({ name: n, path: "idx/" + n }));
  const out = await POOL.detectAll(files, recipe);
  window.STORED = out;
  const res = {}; for (let i = 0; i < names.length; i++) res[names[i] + ".mzfeatf"] = await SHA(out[i]);
  return { res, ms: Math.round(performance.now() - t0) };
}"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None); pg = b.new_context().new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.on("console", lambda m: errs.append(("console." + m.type, m.text)) if m.type == "error" and "404" not in m.text else None)
        pg.goto(URL)
        pg.evaluate(BOOT, [idx, 3])
        def detect():
            r = pg.evaluate(DETECT, [idx, RECIPE])
            for k, v in r["res"].items(): assert v == native[k], (k, v, native[k])
            print("   detect", len(idx), "files:", r["ms"], "ms; per file", [x["ms"] for x in pg.evaluate("PROG")])
        step("the workers detect the files read from OPFS: the .mzfeatf are the native ones", detect)
        def align():
            t = pg.evaluate("""async ([names, recipe]) => { const t0 = performance.now(); const b = await POOL.align(STORED, names.map(n => "idx/" + n), recipe); window.TABLE = b; return { sha: await SHA(b), ms: Math.round(performance.now() - t0) }; }""", [idx, RECIPE])
            assert t["sha"] == native["series.mzfeat"], (t, native["series.mzfeat"]); print("   align", t["ms"], "ms")
        step("alignment and filling in one worker: the .mzfeat is the native one", align)
        def proofs():
            r = pg.evaluate("""async ([names, recipe]) => { const t0 = performance.now();
              const rules = new Uint8Array(await (await fetch("data/regole_tp_3.json")).arrayBuffer());
              const minutes = names.map(n => { const m = /_t(\\d+)min/.exec(n); return m ? +m[1] : null; });
              const r = await POOL.proofs({ table: TABLE, stored: STORED, paths: names.map(n => "idx/" + n), rules, parent: "C21H32N2O2", parentRt: 1.0, minutes, parentMz: 345.253655, recipe });
              return { sha: await SHA(r.table), tried: r.tried, found: r.found, ms: Math.round(performance.now() - t0) }; }""", [idx, RECIPE])
            assert r["sha"] == native["series_evid.mzfeat"], (r, native["series_evid.mzfeat"]); print("   proofs", r["ms"], "ms;", r["tried"], "tried,", r["found"], "found")
        step("hypotheses and graph of the proofs: the .mzfeat with the evid section is the native one", proofs)
        def one_copy():
            # a subview with a nonzero offset gives the same bytes as the full-span table, and a worker killed in the middle of a call leaves the caller's input intact
            r = pg.evaluate("""async ([names, recipe]) => {
              const rules = new Uint8Array(await (await fetch("data/regole_tp_3.json")).arrayBuffer());
              const minutes = names.map(n => { const m = /_t(\\d+)min/.exec(n); return m ? +m[1] : null; });
              const args = t => ({ table: t, stored: STORED, paths: names.map(n => "idx/" + n), rules, parent: "C21H32N2O2", parentRt: 1.0, minutes, parentMz: 345.253655, recipe });
              const big = new Uint8Array(TABLE.length + 4096); big.set(TABLE, 1000);
              const sub = await POOL.proofs(args(big.subarray(1000, 1000 + TABLE.length)));
              const before = await SHA(TABLE), pr = POOL.proofs(args(TABLE));
              const hit = await new Promise(res => { const t = setInterval(() => { const n = POOL._killBusy(); if (n) { clearInterval(t); res(n); } }, 1); pr.then(() => { clearInterval(t); res(0); }, () => { clearInterval(t); res(0); }); });
              const again = await pr;
              return { sub: await SHA(sub.table), again: await SHA(again.table), same: before === await SHA(TABLE), len: TABLE.length, off: TABLE.byteOffset, hit }; }""", [idx, RECIPE])
            assert r["sub"] == native["series_evid.mzfeat"] and r["again"] == native["series_evid.mzfeat"], r
            assert r["same"] and r["off"] == 0, r
            print("   one copy: subview ok, input intact after", "a kill" if r["hit"] else "a run without kill (job ended first)")
        step("one copy per call: a subview with an offset and a retry after a worker death give the native bytes", one_copy)
        def family():
            r = pg.evaluate("""async ([n, recipe]) => { const rec = await POOL.family({ name: n, path: "idx/" + n }, recipe);
              const bad = await POOL.family({ name: n, path: "idx/" + n }, "{not json").then(() => "", e => e.key); return { schema: rec.schema, n: rec.families.length, arcs: rec.families.every(f => Array.isArray(f.arcs)), bad }; }""", [idx[0], RECIPE])
            assert r["schema"] == "famiglia/1" and r["n"] > 0 and r["arcs"] and r["bad"] == "error.badRecipe", r
        step("the record famiglia/1 of a file on demand, and error.badRecipe for a recipe that is not JSON", family)
        def killed():
            pg.evaluate("window.NOTES.length = 0")
            r = pg.evaluate("""async ([names, recipe]) => { const pr = POOL.detectAll(names.map(n => ({ name: n, path: "idx/" + n })), recipe);
              const hit = await new Promise(res => { const t = setInterval(() => { const n = POOL._killBusy(); if (n) { clearInterval(t); res(n); } }, 2); pr.then(() => { clearInterval(t); res(0); }, () => { clearInterval(t); res(0); }); });
              if (!hit) throw new Error("the jobs ended before any worker was busy");
              const out = await pr; const res = {}; for (let i = 0; i < names.length; i++) res[names[i] + ".mzfeatf"] = await SHA(out[i]); return res; }""", [idx, RECIPE])
            for k, v in r.items(): assert v == native[k], k
            assert "tpmine.feat.restarted" in pg.evaluate("window.NOTES"), pg.evaluate("window.NOTES")
            assert pg.evaluate("1 + 1") == 2
        step("a worker killed from outside is replaced, its file runs again, the page is alive", killed)
        def trap():
            pg.evaluate("window.NOTES.length = 0")
            r = pg.evaluate("POOL._die().then(() => 'ok', e => e.key)")
            assert r == "error.featWorker", r
            assert pg.evaluate("window.NOTES").count("tpmine.feat.restarted") == 1
            r = pg.evaluate("""async ([n, recipe]) => SHA(await POOL.detectAll([{ name: n, path: "idx/" + n }], recipe).then(x => x[0]))""", [idx[0], RECIPE])
            assert r == native[idx[0] + ".mzfeatf"]
        step("a trap of the .wasm: the job runs again once, then it is rejected; the pool still works", trap)
        def archive():
            r = pg.evaluate("""async () => { const b = new Uint8Array(100000).map((_, i) => i % 251); await POOL.fs.write("mzlab/feat/a.mzfeatf", b.slice());
              const back = await POOL.fs.read("mzlab/feat/a.mzfeatf"); const same = back.length === b.length && back.every((x, i) => x === b[i]);
              const names = []; for await (const [n] of (await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("feat")).entries()) names.push(n);
              const had = await POOL.fs.exists("mzlab/feat/a.mzfeatf"); await POOL.fs.remove("mzlab/feat/a.mzfeatf"); return { same, names, had, gone: !(await POOL.fs.exists("mzlab/feat/a.mzfeatf")) }; }""")
            assert r == {"same": True, "names": ["a.mzfeatf"], "had": True, "gone": True}, r
        step("the archive worker writes and reads OPFS, no .part is left", archive)
        def cancel():
            r = pg.evaluate("""async ([names, recipe]) => { const pr = POOL.detectAll(names.map(n => ({ name: n, path: "idx/" + n })), recipe).then(() => 'done', e => e.key);
              POOL.cancel(); return pr; }""", [idx, RECIPE])
            assert r in ("tpmine.feat.cancelled", "error.featWorker"), r
            assert pg.evaluate("1 + 1") == 2
        step("cancel stops the workers and rejects the jobs", cancel)
        def inside_cap():
            if not size: print("   (no wasm-opt here: the size is checked by the CI)"); return
            assert size["bytes"] <= size["limit"], f"the hr .wasm is {size['bytes']} bytes, over {size['limit']}"
            print("   hr .wasm:", size)
        step("the .wasm of the site is inside its cap", inside_cap)
        step("no page errors", lambda: [(_ for _ in ()).throw(AssertionError(str(errs[:3]))) for _ in [0] if errs])
        b.close()
finally:
    srv.shutdown(); shutil.rmtree(tmp, ignore_errors=True)
