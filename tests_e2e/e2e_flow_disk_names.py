"""Flow names the run of a maker as the user has it on the disk (`RUN.D`), not as Data lists it (`RUN.mzML`, a file that exists nowhere): in the plan, the samples, the record and the report
of the batch. The names of both kinds find the open file, so a result saved with the old names keeps its traces. Invented runs of tools/agilent_sintetico.py.
Needs the whole site with the readers and the Flow engine (`sito` in tools/verifica_needs.py): without wasm-feat the page has no Start."""
# covers: flow/lazy/flow-button-roles.js, flow/lazy/flow-fix.js, flow/lazy/flow-web-batch.js, flow/lazy/flow-live.js, flow/lazy/flow-samples.js, flow/lazy/flow-evidence.js, flow/lazy/flow-button-programs.js
import json, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
import lib
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico

top = Path(tempfile.mkdtemp(prefix="flow_disk_")) / "series"
for name, n in (("river_0min.D", 120), ("river_10min.D", 110)): agilent_sintetico.write(top, name, n)      # two copies of one run would be one file
PORT = lib.free_port(); URL = f"http://127.0.0.1:{PORT}/"; errs = []
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
DISK = ["river_0min.D", "river_10min.D"]
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pickdir", str(top))
        pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2 && !E.files.some(f => f._pre)")
        assert sorted(pg.evaluate("E.files.map(f => f.file)")) == ["river_0min.mzML", "river_10min.mzML"]
        pg.locator("#flow-start").click(); start = pg.locator("#flow-review").get_by_role("button", name="Start", exact=True); start.wait_for()
        facts = pg.evaluate("FLOW.batch.fromData().then(q => q.files.map(f => [f.name, f.kind]))"); assert sorted(facts) == [[n, "raw"] for n in DISK], facts
        print("  the files of a batch have their names on the disk: ok")

        only = pg.evaluate("FLOW.batch.fromData(['river_0min.D', 'river_10min.mzML', 'gone.D']).then(q => [q.files.map(f => f.name).sort(), q.unreadable.map(u => u.file)])")
        assert only == [DISK, ["gone.D"]], only
        found = pg.evaluate("""async () => { if (!QTOOLS.guided.evidence) await TPLAZY.load("flow-evidence.js"); if (!QTOOLS.guided.programs) await TPLAZY.load("flow-button-programs.js");
            const at = n => QTOOLS.guided.evidence.find(n), i = await QTOOLS.guided.programs.indexes(FLOW, ["river_0min.D", "river_0min.mzML", "gone.D"]);
            return [at("river_0min.D").file?.file, at("river_0min.mzML").file?.file, at("gone.D").why, i.paths.length, i.paths[0] === i.paths[1], i.away]; }""")
        assert found == ["river_0min.mzML", "river_0min.mzML", "closed", 2, True, ["gone.D"]], found
        print("  the name on the disk and the name in Data find the same open file: ok")

        # the pages of the app can be newer than its engine: the first one with Flow finds a maker's run by its name in Data only, and says so with no `MZLAB_DISK_NAMES`
        app = pg.evaluate("""() => { const at = () => FLOW.diskOf("river_0min.mzML"), out = []; window.MZLAB_DESKTOP = true; out.push(at()); window.MZLAB_DISK_NAMES = true; out.push(at());
            delete window.MZLAB_DESKTOP; delete window.MZLAB_DISK_NAMES; return out; }""")
        assert app == ["river_0min.mzML", "river_0min.D"], app
        why = pg.evaluate("[{ detail: 'not open in Data' }, {}].map(f => QTOOLS.guided.words ? QTOOLS.guided.words.left({ file: 'a.raw', reason: 'unreadable', ...f }, 'auto') : '')")
        assert why == ["a.raw is left out: the file cannot be read (not open in Data).", "a.raw is left out: the file cannot be read."], why
        print("  an older engine of the app gets the names of Data, and a file left out has the reason of the engine: ok")

        doc = pg.evaluate("""async () => { const q = await FLOW.batch.fromData(), a = await FLOW.batch.start({ ...q, tp: null }), text = async n => FLOW.batch.read(n).then(b => new TextDecoder().decode(b), () => "");
            const g = a.doc.groups[0].group; return { batch: a.json, plan: await text(g + "/run/plan.json"), samples: await text(g + "/samples.json"), state: a.doc.groups.map(x => x.state), errors: JSON.stringify(a.doc).slice(0, 1500) }; }""")
        for name in ("batch", "plan", "samples"): assert doc[name] and "river_0min.D" in doc[name] and "river_0min.mzML" not in doc[name], (name, doc[name][:600], doc["errors"])
        assert [i["name"] for i in json.loads(doc["plan"])["inputs"] if i["type"] in ("raw", "mzml")] == DISK and doc["state"] == ["complete"], (doc["plan"][:600], doc["errors"])
        print("  the plan, the samples and the report of a run name them so: ok")

        # what is typed in the page reaches the table of Data, which lists the runs as .mzML, and the next run
        expect(start).to_be_enabled(timeout=120000)
        pg.locator(".flow-files summary").first.click()
        for name, minutes in zip(DISK, ("3", "12")):
            field = pg.get_by_label(f"Time of {name}, in minutes"); field.fill(minutes); field.press("Tab")
            pg.wait_for_function("([n, m]) => E.files.some(f => f.file === n && f.time === m)", arg=[name[:-2] + ".mzML", int(minutes)])
        pg.get_by_label("Transformation products of one molecule").check()      # asks for the plan again
        for name, minutes in zip(DISK, ("3", "12")): expect(pg.get_by_label(f"Time of {name}, in minutes")).to_have_value(minutes)
        times = pg.evaluate("FLOW.batch.fromData().then(q => q.files.map(f => [f.name, f.time_min]))"); assert sorted(times) == [[DISK[0], 3], [DISK[1], 12]], times
        print("  a time typed in the page is kept for a maker's run: ok")

        # a .wiff whose first sample has its name is that file; a sample with another name keeps it, as the name tells the samples apart
        wiff = Path(tempfile.mkdtemp(prefix="flow_wiff_"))
        subprocess.run([sys.executable, str(ROOT / "tools/wiff_grande.py"), str(wiff), "--name", "lake", "--samples", "2", "--scans", "60", "--points", "60", "--names", "lake,pond"], check=True, stdout=subprocess.DEVNULL)
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000); pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(wiff / "lake.wiff"), str(wiff / "lake.wiff.scan")])
        pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length === 2 && !E.files.some(f => f._pre)")
        pg.evaluate("async () => { await QTOOLS.ensure(); const { F } = await QTOOLS.flowBoot(QTOOLS.ctx); F.goLate(); await F.whenLate; }")
        names = pg.evaluate("async () => [E.files.map(f => f.file), await FLOW.batch.fromData().then(q => q.files.map(f => [f.name, f.kind])), FLOW.inData('lake.wiff'), FLOW.inData('lake.mzML')]")
        assert names == [["lake.mzML", "pond.mzML"], [["lake.wiff", "raw"], ["pond.mzML", "mzml"]], "lake.mzML", "lake.mzML"], names
        print("  the first sample of a .wiff with its name is the .wiff: ok")
        assert not errs, errs
finally:
    srv.terminate()
