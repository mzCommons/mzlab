"""A feature table of mzMine, MS-DIAL or GNPS2 on the Flow page (flow/lazy/flow-button-import.js). "Open a result" takes all the files of the table together; the report says what is left out and what is kept apart before
anything is made; then the rows are the ones of `mzlab-cli flow import`, each with the ID of the other program, and Save result gives a file that opens again. GNPS2 results without their table say what is missing. Invented tables.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_import_table.py"""
# covers: flow/lazy/flow-button-import.js, flow/lazy/flow-button-lipids.js, flow/lazy/flow-button-package.js, flow/lazy/worker-flow-package.js, flow/lazy/flow-button.js, mzlab/web/tpmine-loader.js, mzlab/web/lang/en/flow-import.js
import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request, zipfile
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_import_table_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DATA = ROOT / "tests" / "data" / "untargeted"
MZMINE = [DATA / "mzmine" / n for n in ("tabella_pos.csv", "annotazioni_pos.csv")]
GNPS2 = [DATA / "mzmine" / n for n in ("fbmn_quant.csv", "fbmn.mgf", "fbmn_edges.csv")] + [DATA / "gnps" / n for n in ("biblioteca.tsv", "rete.tsv")]
MSDIAL = [DATA / "msdial" / "allineamento.txt"]
MZTAB = [DATA / "mztab" / "invented.mztab"]

def cli(*args): return subprocess.run([*cli_command(), *map(str, args)], cwd=ROOT, capture_output=True, encoding="utf-8")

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
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click()
        review, go = pg.locator("#flow-review"), pg.get_by_role("button", name="Show results", exact=True)
        def pick(*files): pg.locator("#flow-open-file").set_input_files([str(f) for f in files])
        def package(files, *more):
            """What the CLI makes of the same files: the loss report and the members of the package."""
            out = tmp / "cli.flowpkg"; o = cli("flow", "import", *files, "--out", out, "--force", "--json", *more); assert o.returncode == 0, o.stderr[-900:]
            with zipfile.ZipFile(out) as z: return json.loads(o.stdout), {n: z.read(n) for n in z.namelist()}
        def saved():
            pg.get_by_role("tab", name="Export").click()
            with pg.expect_download() as d: pg.get_by_role("button", name="Save result").click()
            to = tmp / d.value.suggested_filename; d.value.save_as(to)
            with zipfile.ZipFile(to) as z: return to, {n: z.read(n) for n in z.namelist()}
        def table():
            expect(review.locator("tbody tr").first).to_be_visible(timeout=120000)
            return review.locator("tbody tr").evaluate_all("all => all.map(r => [r.dataset.uid, ...[...r.cells].map(c => c.innerText)])")
        def same(ours, cli):
            """Every member but the record, which names the program that ran."""
            assert set(ours) == set(cli); differ = [n for n in ours if ours[n] != cli[n]]
            assert set(differ) <= {"prov.json", "manifest.json"}, differ

        def reported():
            pick(*MZMINE); expect(go).to_be_enabled(); doc, _ = package(MZMINE)
            expect(review).to_contain_text(f"mzMine: {doc['features']} rows, {len(doc['samples'])} samples."); expect(review.locator("tbody tr")).to_have_count(0)
            text = review.inner_text()
            for l in doc["loss"]: assert l["code"] == "polarity" or f"{l['count']} {l['text']}" in text, l
            assert "--" not in text, "an option of the CLI on the page"
            review.get_by_role("button", name="Cancel").click(); expect(go).to_have_count(0); expect(pg.locator("#flow-page")).to_contain_text("Open data files to build a table of compounds."); pick(*MZMINE)
        step("the report says what the table holds and what it loses, before anything is made", reported)

        def opened():
            mode = pg.get_by_label("Ion mode"); expect(mode).to_be_visible(); mode.select_option("positive"); go.press("Enter")
            before = table(); doc, members = package(MZMINE, "--polarity", "positive"); assert len(before) == doc["features"]
            expect(review).to_contain_text("Table from mzMine"); expect(review.locator(".flow-table thead")).not_to_contain_text("Level")   # a name of another program has no level
            ids = {r["id"]: r["external_id"] for r in json.loads(members["outputs/import.json"])["rows"]}
            attrib = json.loads(next(v for n, v in members.items() if n.startswith("attrib/")))
            # the table puts the best rows first, so its first row is found in the document by its key
            first = review.locator("tbody tr").first; first.get_by_role("button").press("Enter"); review.locator(".flow-inspector").get_by_role("button", name="All details").click()
            expect(review.locator(".flow-facts > div").filter(has_text="mzMine ID").locator("dd")).to_have_text(ids[next(r["id"] for r in attrib["rows"] if r["row_uid"] == before[0][0])])
            pg.keyboard.press("Escape"); expect(first.get_by_role("button")).to_be_focused(); expect(pg.locator("#flow-panel-identify")).not_to_contain_text("SIRIUS")
            to, ours = saved(); same(ours, members)
            review.get_by_role("button", name="New run").click(); pick(to); assert table() == before; expect(review).to_contain_text("Table from mzMine")
        step("the rows are the ones of `flow import`, with the ID of the other program; the saved file opens again", opened)

        def together():
            for files, name in ((GNPS2, "mzMine"), (MSDIAL, "MS-DIAL"), (MZTAB, "mzTab-M")):
                pick(*files); expect(go).to_be_enabled(); doc, members = package(files); expect(review).to_contain_text(f"{name}: {doc['features']} rows")
                expect(pg.get_by_label("Ion mode")).to_have_count(0 if doc["polarity"] else 1)
                go.click(); assert len(table()) == doc["features"]; same(saved()[1], members)
        step("an FBMN table with its GNPS2 files, an MS-DIAL alignment and an mzTab-M file", together)

        def missing():
            pick(GNPS2[3]); expect(review).to_contain_text("The table could not be imported."); expect(go).to_have_count(0)
            assert "err." not in review.inner_text() and "{" not in review.inner_text(), review.inner_text()
            pick(*MSDIAL); expect(go).to_be_enabled(); pick(*MZMINE); expect(review).to_contain_text("mzMine: "); expect(go).to_have_count(1)
        step("GNPS2 results alone say what is missing, and another choice takes the place of an open report", missing)

        def lipids():
            table_, names, standards = (tmp / n for n in ("lipids.csv", "names.csv", "standards.csv"))
            samples = [f"S{k}.mzML" for k in range(1, 9)]
            table_.write_text("id,mz,rt" + "".join(f",datafile:{s}:area" for s in samples) + "".join(f"\n{i},{mz},5" + f",{area}" * 8 for i, mz, area in ((1, 700, 1000), (2, 760.5, 500), (3, 540.5, 70), (4, 720.5, 9))) + "\n")
            names.write_text("id,compound_name,method,adduct\n2,PC 34:1,matchedlipid,[M+H]+\n3,Cer d18:1/16:0,matchedlipid,[M+H]+\n4,PC 32:0,matchedlipid,[M+H]+\n4,PE 35:0,matchedlipid,[M+H]+\n")
            standards.write_text("id,class,conc,unit\n1,PC,10,nM\n")
            pick(table_, names); expect(go).to_be_enabled(); field = pg.get_by_label("Internal standards (CSV)")
            field.set_input_files({"name": "bad.csv", "mimeType": "text/csv", "buffer": b"id\n1\n"}); expect(review).to_contain_text("The file of internal standards cannot be used")
            field.set_input_files(str(standards)); box = pg.get_by_role("region", name="Total of each class in each sample"); expect(box).to_be_visible()
            rows = box.locator("tbody tr").evaluate_all("all => all.map(r => [...r.cells].map(c => c.innerText.replace(/\\s+/g, ' ')))")
            assert ["PC", "Absolute", "nM", *["5"] * 8] in rows and ["Cer", "Relative no standard for this class", "area", *["70"] * 8] in rows, rows
            expect(review).to_contain_text("Tried on an invented mixture only"); expect(review).to_contain_text("Left out of the sums: 1")
            text = review.inner_text(); assert not any(x in text for x in ("warn.", "flow.lipids", "undefined")), text
            with pg.expect_download() as d: pg.get_by_role("button", name="Save amounts (CSV)").click()
            to = tmp / d.value.suggested_filename; d.value.save_as(to)
            assert to.name == "lipids.lipid-amounts.csv" and to.read_text(encoding="utf-8") == cli("quant", "lipids", table_, names, "--standards", standards).stdout
        step("lipid amounts by class: absolute with the standard of the class, relative without; the CSV is the one of `quant lipids`", lipids)

        def widths():
            for w, h in ((1440, 900), (1024, 768), (768, 1024), (640, 400), (390, 844)):
                pg.set_viewport_size({"width": w, "height": h}); assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), w
        step("the report fits desktop, tablet, zoom and phone widths", widths)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
