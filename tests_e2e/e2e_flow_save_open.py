"""A result of the Flow page as one file (`flowpkg/1`; flow/lazy/flow-button-package.js, worker-flow-package.js). A high-resolution run of two demo files with a library: Save result gives the bytes of `mzlab-cli flow save` on
the same run folder; Last results after a reload and Open a result in a browser that never ran it show the same rows and keys; without the raw files the page says so; a decision of `table attrib` comes back; a damaged file and one dropped on Data. The spectra for SIRIUS and GNPS2 carry the row IDs of the table and are the files of `mzlab-cli table spectra`, and their result tables (invented) come back on those rows, in the saved file too.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_save_open.py"""
# covers: flow/lazy/flow-button-package.js, flow/lazy/flow-button-programs.js, flow/lazy/worker-flow-package.js, flow/lazy/worker-flow-wasm.js, flow/lazy/flow-button-result.js, mzlab/web/tpmine-loader.js
import base64, json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib_flow import add_library  # noqa: E402
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_save_open_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_lib, add_wasm; add_wasm(site); add_lib(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
LIB = b"NAME: Invented A\nPRECURSORMZ: 315.1483\nPRECURSORTYPE: [M+H]+\nIONMODE: Positive\nNum Peaks: 3\n120.05 100\n200.10 60\n315.1483 20\n\n"
# the folder of the group in OPFS, as `flow batch` lays it out: { path: base64 }
FOLDER = """async () => {
  let d = await navigator.storage.getDirectory(); for (const n of ["mzlab", "flow", "batch", "g1"]) d = await d.getDirectoryHandle(n);
  const out = {}, b64 = b => { let s = ""; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
  const read = async (at, dir) => { for await (const [n, h] of at.entries()) if (h.kind === "file") out[dir + n] = b64(new Uint8Array(await (await h.getFile()).arrayBuffer())); else await read(h, dir + n + "/"); };
  await read(d, ""); return out;
}"""
DROP = """b64 => { const t = new DataTransfer(); t.items.add(new File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], "again.flowpkg"));
  document.body.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: t })); }"""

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
        def page(files=(), **more):
            """A browser with a storage of its own, on the Flow page, with `files` open in Data."""
            pg = b.new_context(**{"viewport": {"width": 1280, "height": 800}, "reduced_motion": "reduce", **more}).new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            if files:
                pg.set_input_files("#pick", [str(f) for f in files])
                pg.wait_for_function("(n) => typeof E !== 'undefined' && E.files && E.files.length >= n", arg=len(files))
            pg.locator("#flow-start").click()
            if files: pg.get_by_label("All signals").check()   # the example files propose their molecule
            return pg
        def full(pg, link):
            """A row opens its card; the whole page of the compound is one button further."""
            link.click(); pg.locator("#flow-review .flow-inspector").get_by_role("button", name="All details").click()

        def rows(pg):
            """Every row of the table: its key and what the user reads."""
            expect(pg.locator("#flow-review .flow-table tbody tr").first).to_be_visible(timeout=120000)
            more = pg.get_by_role("button", name="Show more")
            while more.is_visible(): more.click()
            return pg.locator("#flow-review .flow-table tbody tr").evaluate_all("all => all.map(r => [r.dataset.uid, ...[...r.cells].map(c => c.innerText + '|' + c.title)])")
        def save(pg):
            pg.get_by_role("tab", name="Export").click()
            with pg.expect_download() as d: pg.get_by_role("button", name="Save result").click()
            expect(pg.get_by_role("button", name="Save result")).to_be_enabled()
            return d.value.suggested_filename, Path(d.value.path()).read_bytes()
        def pick(pg, name, data): pg.locator("#flow-open-file").set_input_files({"name": name, "mimeType": "application/octet-stream", "buffer": data})
        ran, made = page(RAW), {}

        def saved():
            start = ran.locator("#flow-review").get_by_role("button", name="Start", exact=True)
            expect(start).to_be_enabled(timeout=120000); expect(ran.locator("#flow-last")).to_be_hidden()
            ran.get_by_role("tab", name="Identify").click()
            add_library(ran, LIB)
            expect(ran.get_by_role("tab", name="Identify")).to_contain_text("1 librar"); expect(start).to_be_enabled(timeout=120000)
            start.click()
            made["rows"] = rows(ran); assert len(made["rows"]) > 5 and all(r[0] for r in made["rows"]), made["rows"][:3]
            name, made["pkg"] = save(ran); assert name == "flow-g1.flowpkg", name
            for path, text in ran.evaluate(FOLDER).items():
                to = tmp / "g1" / path; to.parent.mkdir(parents=True, exist_ok=True); to.write_bytes(base64.b64decode(text))
            o = cli("flow", "save", tmp / "g1" / "run", "--out", tmp / "cli.flowpkg", "--json"); assert o.returncode == 0, o.stderr[-900:]
            assert made["pkg"] == (tmp / "cli.flowpkg").read_bytes(), "Save result does not give the file of flow save"
            info = json.loads(o.stdout); assert info["shown"] == "attrib/gap.json" and info["problem"] is None, info
        step("Save result gives the bytes of `flow save` on the same run", saved)

        def with_files():
            pick(ran, "kept.flowpkg", made["pkg"])
            expect(ran.locator("#flow-review-title")).to_have_text("Flow results: kept.flowpkg"); assert rows(ran) == made["rows"]
            expect(ran.get_by_text("The raw files are not open")).to_have_count(0)
        step("opened beside its raw files: the same rows, and no word about the traces", with_files)

        def reload():
            ran.reload(); ran.wait_for_selector("#drop", state="attached"); ran.locator("#flow-start").click()
            last = ran.get_by_role("button", name="Last results"); expect(last).to_be_visible(); last.press("Enter")
            assert rows(ran) == made["rows"]; expect(ran.locator("#flow-review-title")).to_be_focused(); expect(last).to_be_hidden()
            assert save(ran)[1] == made["pkg"], "the package of the reopened results is another one"
            ran.get_by_role("button", name="New run").click(); expect(last).to_be_visible(); expect(ran.locator("#flow-review-title")).to_have_text("Files and settings")   # the session opens its files again
        step("after a reload Last results shows them again, and saves the same file", reload)

        def elsewhere():
            for size in ({"width": 1440, "height": 900}, {"width": 1024, "height": 768}, {"width": 768, "height": 1024}):
                pg = page(viewport=size, has_touch=size["width"] < 1400)
                expect(pg.locator("#flow-last")).to_be_hidden()
                pick(pg, "kept.flowpkg", made["pkg"]); assert rows(pg) == made["rows"]
                expect(pg.get_by_text("The raw files are not open")).to_contain_text("HRMS-0min.mzML, HRMS-10min.mzML")
                assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), size
                assert save(pg) == ("flow-kept.flowpkg", made["pkg"])
                pick(pg, "flow-kept.flowpkg", made["pkg"]); rows(pg); assert save(pg)[0] == "flow-kept.flowpkg"      # the prefix once
                pg.context.close()
        step("in a browser that never ran it: the same rows, the raw files named, the same file saved again", elsewhere)

        def product_rows(pg):
            rows(pg)  # Expand the table before scrolling lazy previews into view.
            cells = pg.locator("#flow-review .flow-table tbody td.tp-preview")
            expect(cells.first.locator("button svg").first).to_be_visible(timeout=120000)
            for cell in cells.all():
                cell.scroll_into_view_if_needed()
                expect(cell).not_to_have_attribute("aria-busy", "true", timeout=120000)
            return rows(pg)

        def molecule():
            pg = page(RAW); review = pg.locator("#flow-review"); pg.get_by_label("One molecule").check()
            start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(timeout=120000); start.click(); before = product_rows(pg); name, data = save(pg)
            folder = tmp / "tp"
            for path, text in pg.evaluate(FOLDER).items():
                to = folder / path; to.parent.mkdir(parents=True, exist_ok=True); to.write_bytes(base64.b64decode(text))
            word = json.loads((folder / "parent.json").read_text())["name"]; assert word and before[0][1].startswith(word), before[0]
            o = cli("flow", "save", folder / "run", "--out", tmp / "tp.flowpkg", "--json"); assert o.returncode == 0, o.stderr[-900:]
            assert data == (tmp / "tp.flowpkg").read_bytes(), "Save result does not give the file of flow save"
            other = page(); pick(other, "kept.flowpkg", data)
            after = product_rows(other)
            assert len(after) == len(before)
            assert after[0] == before[0]  # The stored parent drawing is unchanged.
            # Without traces a drawing that needs them becomes the net change of the formula or a dash; the difference column keeps the changes.
            endings = [next(c for i, c in enumerate(row[1:], 1) if i != 3 and c.startswith(("+", "−"))).split(" ", 1)[-1].split("|")[0] for row in before[1:]]  # not the structure cell (3), which says the net change too
            assert endings == ["ΔFormula = 0", "−H2 +O2", "+O", "+O2", "−H2"], (endings, before)
            # the product with the composition of the parent says the measured difference and that the formula is unchanged (#9071)
            assert any(c.split("|")[0] == "−0.0001 ΔFormula = 0" for c in before[1][1:]), before[1]
            for original, reopened in zip(before[1:], after[1:], strict=True):
                assert reopened[3] == original[3] or "|Open raw files" in reopened[3], (original, reopened)  # no drawing: the net change, or a dash
                assert reopened[:3] + reopened[4:] == original[:3] + original[4:], (original, reopened)
            assert save(other)[1] == data
            pg.context.close(); other.context.close()
        step("a search for products opens again with the name of its molecule", molecule)

        def opened_later():
            """The raw files are opened after the saved result, one at a time, as the page asks: the page of a compound and the table follow without a new visit."""
            pg = page(); pick(pg, "kept.flowpkg", made["pkg"]); rows(pg); full(pg, pg.locator("#flow-review tbody button").first)
            one, data = pg.locator("#flow-review .flow-one"), pg.get_by_role("button", name="Open in Data")
            expect(one).to_contain_text("HRMS-0min.mzML, HRMS-10min.mzML"); expect(data).to_be_disabled()
            pg.set_input_files("#pick", str(RAW[0])); pg.locator("#flow-start").click()
            expect(one.get_by_text("The signal is in the raw files")).not_to_contain_text("HRMS-0min.mzML"); expect(one).to_contain_text("HRMS-10min.mzML")
            pg.set_input_files("#pick", str(RAW[1])); pg.locator("#flow-start").click()
            expect(one.get_by_text("The signal is in the raw files")).to_have_count(0); expect(one.locator("svg").first).to_be_visible(); expect(data).to_be_enabled()
            pg.locator("#flow-review .flow-back").click(); expect(pg.get_by_text("The raw files are not open")).to_have_count(0)
            pg.context.close()
        step("raw files opened after the saved result: the compound shows its signal and nothing asks for them any more", opened_later)

        def by_mass():
            """The engine finds the first ion, in the run and in its saved file, by the m/z the CLI finds it with."""
            table = tmp / "g1" / "run" / "gap.mzfeat"; first = json.loads(cli("table", "attrib", table, "--samples", tmp / "g1" / "samples.json", "--json").stdout)["rows"][0]
            want = json.loads(cli("table", "row", table, "--mz", first["mz"], "--json").stdout)["rows"]; assert want
            ran.get_by_role("button", name="Last results").click(); rows(ran)
            other = page(); pick(other, "kept.flowpkg", made["pkg"]); rows(other)
            for pg in (ran, other):
                pg.locator(".flow-ion-search summary").first.click()
                pg.get_by_label("Ion m/z").fill(str(first["mz"])); pg.get_by_label("Ion m/z").press("Enter")
                expect(pg.locator("#flow-review")).to_contain_text(f"Matching rows: {len(want)}")
                assert first["row_uid"] in [r[0] for r in rows(pg)]
            other.context.close()
            ran.get_by_role("button", name="New run").click()                    # Last results is hidden while a result is open: the steps below start from it
        step("a search by mass finds the same rows in the run, in its saved file and in the CLI", by_mass)

        def decided():
            run = tmp / "g1" / "run"; key = made["rows"][0][0]; row = json.loads(cli("table", "attrib", run / "gap.mzfeat", "--samples", tmp / "g1" / "samples.json", "--json").stdout)
            one = next(r["id"] for r in row["rows"] if r["row_uid"] == key)
            o = cli("table", "attrib", run / "gap.mzfeat", "--samples", tmp / "g1" / "samples.json", "--decide", one, "--level", "L3", "--reason", "checked", "--date", "2026-12-22"); assert o.returncode == 0, o.stderr[-900:]
            o = cli("flow", "save", run, "--out", tmp / "decided.flowpkg", "--json"); assert o.returncode == 0 and json.loads(o.stdout)["decisions"] == 1, (o.stdout[-600:], o.stderr[-600:])
            pg = page(); pick(pg, "decided.flowpkg", (tmp / "decided.flowpkg").read_bytes())
            got = {r[0]: r for r in rows(pg)}; assert got[key][3].startswith("L3") and list(got) == [r[0] for r in made["rows"]], got[key]
            pg.get_by_role("button", name="Decided (1)").click(); expect(pg.locator("#flow-review .flow-table tbody tr")).to_have_count(1)
            full(pg, pg.locator("#flow-review tbody button").first); expect(pg.locator("#flow-review .flow-facts")).to_contain_text("L3, checked, 2026-12-22")
            # dropped on Data, and a file with a changed byte
            pg.evaluate("setView('data')"); pg.evaluate(DROP, base64.b64encode(made["pkg"]).decode())
            expect(pg.locator("#flow-review-title")).to_have_text("Flow results: again.flowpkg"); assert rows(pg) == made["rows"]
            bad = bytearray(made["pkg"]); bad[len(bad) // 2] ^= 1; pick(pg, "bad.flowpkg", bytes(bad))
            expect(pg.locator("#flow-review")).to_contain_text("The result could not be opened."); expect(pg.locator("#flow-review")).not_to_contain_text("err.")
            pg.context.close()
        step("a decision comes back, a dropped file opens, a damaged one says why it does not", decided)

        def programs():
            """The run is in view (Last results). Two spectra go out; an invented name of each program comes back for them."""
            ran.get_by_role("button", name="Last results").click(); before = rows(ran)
            ran.get_by_role("tab", name="Identify").click(); panel = ran.locator("#flow-panel-identify")
            with ran.expect_download() as d: panel.get_by_role("button", name="Save MS2 spectra (.mgf)").click()
            mgf = Path(d.value.path()).read_bytes().decode(); ids = re.findall(r"^FEATURE_ID=(\d+)$", mgf, re.M); mz = re.findall(r"^PEPMASS=([\d.]+)", mgf, re.M)
            assert d.value.suggested_filename == "g1.mgf" and len(ids) >= 2, mgf[:400]
            with ran.expect_download() as d: panel.get_by_role("button", name="Save areas for GNPS2 (.csv)").click()
            quant = Path(d.value.path()).read_text(); assert quant.startswith("row ID,") and len(quant.splitlines()) == len(before) + 1, quant[:300]
            with ran.expect_download() as d: panel.get_by_role("button", name="Save for SIRIUS (.ms)").click()
            ms = Path(d.value.path()).read_bytes().decode(); assert d.value.suggested_filename == "g1.ms" and ms.count(">compound ") == len(ids), ms[:400]
            # both are the files of `table spectra` on the table of the run
            named = tmp / "named"; named.mkdir(); o = cli("--cache", tmp / "cache", "file", "index", *RAW); assert o.returncode == 0, o.stderr[-900:]
            for raw, one in zip(RAW, json.loads(o.stdout)["files"]): shutil.copy2(tmp / "cache" / one["key"], named / f"{raw.stem}.mzidx")
            for kind, page_file in (("mgf", mgf), ("sirius", ms)):
                to = tmp / f"cli.{kind}"; o = cli("table", "spectra", tmp / "g1" / "run" / "gap.mzfeat", "--samples", tmp / "g1" / "samples.json", "--index", named, "--format", kind, "--out", to); assert o.returncode == 0, o.stderr[-900:]
                assert page_file.encode() == to.read_bytes(), f"the {kind} file of the page is not the one of table spectra"
            sirius = "mappingFeatureId\tname\tmolecularFormula\tsmiles\tInChIkey2D\tConfidenceScoreExact\tConfidenceScoreApproximate\n" + f"{ids[0]}\tInvented S\tC9H9\tC\tAAAAAAAAAAAAAA\t-Infinity\t0.71\n999999\tNobody\tC\tC\tB\t0.1\t0.1\n"
            gnps = "#Scan#\tCompound_Name\tMQScore\tSharedPeaks\tMassDiff\tSpecMZ\n" + f"{ids[1]}\tInvented G\t0.93\t8\t0.0001\t{mz[1]}\n"
            files = [{"name": n, "mimeType": "text/plain", "buffer": t.encode()} for n, t in (("structure_identifications.tsv", sirius), ("merged_results_with_gnps.tsv", gnps))]
            ask = panel.get_by_role("button", name="Read results from SIRIUS"); expect(ask).to_be_disabled(); expect(ask).to_have_attribute("title", re.compile("desktop app"))   # SIRIUS answers no web page
            panel.locator("section input[type=file]").set_input_files(files)
            expect(panel).to_contain_text("structure_identifications: 1 of 2 results are on a row"); expect(panel).to_contain_text("Left out: 1 with a row ID that this table does not have (999999)")
            def back(pg):
                pg.get_by_role("button", name="SIRIUS and GNPS2 (2)").click(); shown = pg.locator("#flow-review .flow-table tbody tr"); expect(shown).to_have_count(2)
                assert {t.split(": ")[1] for t in shown.locator("small").all_inner_texts()} == {"Invented S", "Invented G"}
                full(pg, shown.filter(has_text="Invented S").get_by_role("button")); expect(pg.locator("#flow-review .flow-one")).to_contain_text("Invented S: SIRIUS, predicted structure, Score 0.71"); pg.keyboard.press("Escape")
            back(ran); expect(ran.get_by_role("tab", name="Identify")).to_contain_text("2 from SIRIUS or GNPS2")
            ran.get_by_role("button", name=re.compile(r"^All \(")).click(); after = rows(ran)
            assert [[r[0], *r[2:]] for r in after] == [[r[0], *r[2:]] for r in before], "another program changed a level or a measure"
            # the same file as the CLI: table attrib --return beside the table, then flow save
            run = tmp / "g1" / "run"; (run / "gap.attrib.json").unlink(missing_ok=True); asked = []
            for f in files: to = tmp / f["name"]; to.write_bytes(f["buffer"]); asked += ["--return", to]
            o = cli("table", "attrib", run / "gap.mzfeat", "--samples", tmp / "g1" / "samples.json", *asked, "--out", run / "gap.hits.json"); assert o.returncode == 0, o.stderr[-900:]
            o = cli("flow", "save", run, "--out", tmp / "hits.flowpkg", "--json"); assert o.returncode == 0, o.stderr[-900:]
            whole = save(ran)[1]
            assert whole == (tmp / "hits.flowpkg").read_bytes(), "Save result does not give the file of flow save with the results of the other programs"
            # a saved result: they are there again, go away, and can be added to it
            pg = page(viewport={"width": 768, "height": 1024}); pick(pg, "hits.flowpkg", whole); rows(pg); back(pg)
            pg.get_by_role("tab", name="Identify").click(); box = pg.locator("#flow-panel-identify section").filter(has=pg.locator("input[type=file]"))
            box.get_by_role("button", name="Save MS2 spectra (.mgf)").click(); expect(box).to_contain_text("Open them in Data first: HRMS-0min.mzML, HRMS-10min.mzML")
            box.get_by_role("button", name="Remove these results").click(); expect(pg.get_by_role("button", name="SIRIUS and GNPS2 (2)")).to_have_count(0); assert save(pg)[1] == made["pkg"]
            pg.get_by_role("tab", name="Identify").click(); box.locator("input").set_input_files(files); back(pg); assert save(pg)[1] == whole
            pg.get_by_role("tab", name="Identify").click(); box.locator("input").set_input_files({"name": "x.tsv", "mimeType": "text/plain", "buffer": b"a\tb\n1\t2\n"})
            expect(box.get_by_role("status")).to_have_text(re.compile("^This file is not a result table")); expect(pg.get_by_role("button", name="SIRIUS and GNPS2 (2)")).to_have_count(1)
            assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth"); pg.context.close()
        step("SIRIUS and GNPS2: spectra out with the row IDs, their names back on the rows, in the saved file too", programs)

        def mztab():
            """The table of the run as mzTab-M: the bytes of the step `export.mztab` of the CLI. A saved result without its raw files says which to open."""
            ran.get_by_role("tab", name="Export").click()
            with ran.expect_download() as d: ran.get_by_role("button", name="Save the table (mzTab-M)").click()
            plan = tmp / "mztab.json"; refs = {"table": "file:gap.mzfeat", "samples": "file:samples.json"}
            plan.write_text(json.dumps({"format": "mzflow/2", "inputs": [{"name": "gap.mzfeat", "type": "table"}, {"name": "samples.json", "type": "samples"}], "steps": [{"id": "mz", "step": "export.mztab@1", "in": refs}]}))
            o = cli("flow", "run", plan, "--in", tmp / "g1" / "run" / "gap.mzfeat", tmp / "g1" / "samples.json", "--out", tmp / "mztab"); assert o.returncode == 0, o.stderr[-900:]
            assert d.value.suggested_filename == "g1.mzTab" and Path(d.value.path()).read_bytes() == (tmp / "mztab" / "mz.mzTab").read_bytes()
            pg = page(); pick(pg, "other.flowpkg", made["pkg"]); rows(pg); pg.get_by_role("tab", name="Export").click(); pg.get_by_role("button", name="Save the table (mzTab-M)").click()
            expect(pg.locator("#flow-panel-export")).to_contain_text("This file needs the raw files. Open them in Data first: HRMS-0min.mzML, HRMS-10min.mzML"); pg.context.close()
        step("mzTab-M: the bytes of the export step of the CLI, and which raw files it needs", mztab)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
