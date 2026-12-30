"""The regulatory lists of the Identify step and the two polarities of the results (#7521), with the real engine. Lists: grey without a library and on unit-resolution files; with one, `annot.regulatory`
is in the run and its record, the compounds on a list have a line and a tab, and their page names each list; cleared, the step leaves the run. Polarities: the accurate-mass examples and the same files written again
as negative (two protons lighter) give two groups; a row says that the other polarity shows its compound, its page names the ion there, and Export has the pairs, the bytes of `mzlab-cli flow batch`.
The library is made from the MS2 spectra of an example, with invented names; the lists are the invented ones of crates/mzlab-cli/tests/data/normative_screen.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_lists_polarity.py"""
# covers: flow/lazy/flow-button-lists.js, flow/lazy/flow-button-pairs.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-compound.js, flow/lazy/flow-web-batch.js, mzlab/web/lang/en/flow-lists.js, mzlab/web/lang/en/flow-both.js
import base64, json, os, re, shutil, struct, subprocess, sys, tempfile, threading, urllib.request, zlib
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib_flow import add_library  # noqa: E402
from cli_cmd import cli_command

from lib import Steps  # noqa: E402
step = steps = Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

DEMO = ROOT / "mzlab" / "web" / "esempi"; NAMES = ["HRMS-0min", "HRMS-10min"]; LISTED = "QUILLICACIDXAA-UHFFFAOYSA-N"; PROTONS = 2 * 1.007276
tmp = Path(tempfile.mkdtemp(prefix="flow_lists_"))

ARRAY = re.compile(r"(<binaryDataArray encodedLength=\")\d+(\">(?:(?!</binaryDataArray>).)*?m/z array(?:(?!</binaryDataArray>).)*?<binary>)([^<]*)", re.S)
def masses(coded): raw = zlib.decompress(base64.b64decode(coded)); return struct.unpack(f"<{len(raw) // 8}d", raw)
def lighter(text):
    """The same file as a negative one: each ion has lost two protons."""
    def moved(m): b = base64.b64encode(zlib.compress(struct.pack(f"<{len(masses(m[3]))}d", *[v - PROTONS for v in masses(m[3])]))).decode(); return f"{m[1]}{len(b)}{m[2]}{b}"
    text = ARRAY.sub(moved, text).replace('accession="MS:1000130" name="positive scan"', 'accession="MS:1000129" name="negative scan"').replace("FTMS + c", "FTMS - c")
    return re.sub(r'(name="(?:selected ion m/z|isolation window target m/z)" value=")([\d.]+)', lambda m: f"{m[1]}{float(m[2]) - PROTONS:.6f}", text)
def library():
    """An MGF record for each precursor of the MS2 spectra of the second example; all of them have the key of one listed compound."""
    best = {}
    for s in re.findall(r"<spectrum .*?</spectrum>", (DEMO / (NAMES[1] + ".mzML")).read_text(encoding="utf-8"), re.S):
        ion = re.search(r'name="selected ion m/z" value="([\d.]+)', s)
        if not ion: continue
        mz, y = [masses(b) for b in re.findall(r"<binary>([^<]*)", s)][:2]
        if sum(y) > best.get(round(float(ion[1]), 1), (0,))[0]: best[round(float(ion[1]), 1)] = (sum(y), ion[1], mz, y)
    return "".join(f"BEGIN IONS\nNAME=Alpha{n}\nINCHIKEY={LISTED}\nPEPMASS={ion}\nCHARGE=1+\nIONMODE=Positive\n" + "".join(f"{m:.5f} {i:.1f}\n" for m, i in zip(mz, y)) + "END IONS\n\n" for n, (_, ion, mz, y) in enumerate(best.values()))

(tmp / "neg").mkdir(); (tmp / "lists").mkdir()
both = [DEMO / (n + ".mzML") for n in NAMES]
for n in NAMES: p = tmp / "neg" / (n + "-neg.mzML"); p.write_text(lighter((DEMO / (n + ".mzML")).read_text(encoding="utf-8")), encoding="utf-8"); both.append(p)
mgf = tmp / "own.mgf"; mgf.write_text(library(), encoding="utf-8")
def native(*args): subprocess.run([*cli_command(), *map(str, args)], cwd=ROOT, check=True, capture_output=True)
native("db", "normative", "pack", ROOT / "crates/mzlab-cli/tests/data/normative_screen", tmp / "lists")
native("flow", "batch", *both, "--lib", mgf, "--lists", tmp / "lists" / "normative.mzsus", "--out", tmp / "native")

site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_lib, add_wasm; add_wasm(site); add_lib(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))
shutil.rmtree(site / "static" / "normative", ignore_errors=True); shutil.copytree(tmp / "lists", site / "static" / "normative")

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
        def visit(files):
            """A page with these files open and the Flow page on its settings, for all the signals."""
            pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("window.MZLAB_AUTO_CATALOGS=true;try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(f) for f in files])
            pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(files)}"); pg.locator("#flow-start").click()
            review = pg.locator("#flow-review"); review.get_by_label("All signals").check(); expect(review.get_by_role("button", name="Start", exact=True)).to_be_enabled()
            card = review.get_by_role("tab", name=re.compile("^Identify")); card.click()
            return pg, review, review.get_by_role("checkbox", name="Regulatory lists"), card
        why = lambda tick: tick.evaluate("t => t.closest('label').title")
        def unit():
            pg, _, tick, _ = visit([DEMO / "FullScan-0min.mzML"]); expect(tick).to_be_disabled(); assert "accurate-mass" in why(tick), why(tick); pg.close()
        step("unit-resolution files cannot use the lists, and the tooltip says why", unit)
        pg, review, tick, card = visit(both); start = review.get_by_role("button", name="Start", exact=True); again = review.get_by_role("button", name=re.compile("^New run|^Run again|^Back"))
        read = lambda name: pg.evaluate("n => FLOW.batch.read(n).then(t => new TextDecoder().decode(t))", name)
        def ready():
            expect(tick).to_be_disabled(); assert "library" in why(tick), why(tick); expect(card).not_to_contain_text("regulatory lists")
            add_library(pg, mgf.read_text(encoding="utf-8"), "own.mgf"); expect(tick).to_be_enabled(); expect(tick).to_be_checked(); expect(card).to_contain_text("regulatory lists"); expect(card).to_contain_text("1 library")
            tick.uncheck(); expect(card).not_to_contain_text("regulatory lists"); tick.check(); expect(card).to_contain_text("regulatory lists"); expect(start).to_be_enabled()
        step("the lists wait for a library, then they are on until the user clears them", ready)
        def run():
            start.click(); tab = review.get_by_role("button", name=re.compile(r"^On lists \(\d+\)")); expect(tab.first).to_be_visible(timeout=90000)
            act = json.loads(read("g1/run/prov.json"))["activity"]["reg"]; assert act["step"] == "annot.regulatory@1", act
            assert read("g1/run/reg.json") == (tmp / "native/g1/run/reg.json").read_text(encoding="utf-8"), "the site and the CLI do not write the same reg.json"
            reg = json.loads(read("g1/run/reg.json")); assert reg["regulatory"]["roles"]["samples"] == 2 and all(("presence" in r) == bool(r["regulatory"]) for r in reg["rows"]), reg["regulatory"]
            tab.first.click(); rows = review.locator(".flow-table").first.locator("tbody tr"); expect(rows.first).to_contain_text("On 2 lists"); rows.first.get_by_role("button").first.click(); review.locator(".flow-inspector").get_by_role("button", name="All details").click()
            one = review.locator(".flow-one"); one.locator("summary", has_text="Regulatory lists").click(); expect(one.locator("li", has_text="Invented Act A, EU, Annex I, no. 2")).to_be_visible(); expect(one.locator("li", has_text="Invented Rule C, US, Table 2, no. 7, MCL 4 ng/L")).to_be_visible()
            pg.keyboard.press("Escape"); expect(one).to_have_count(0)
        step("the compounds on a list have a line, a tab and the lists in their page, the same as in the CLI", run)
        def pairs():
            said = json.loads(read("batch.json"))["pairs"]; assert said == [{"positive": "g1", "negative": "g2", "csv": "pairs/g1_g2.csv", "pair": "pairs/g1_g2.pair.json"}], said
            for name in ("csv", "pair"): assert read(said[0][name]) == (tmp / "native" / said[0][name]).read_text(encoding="utf-8"), "the site and the CLI do not write the same " + said[0][name]
            expect(review.locator("h3", has_text=re.compile("^High resolution, MS1 and DDA, (positive|negative)$"))).to_have_count(2)
            mutual = {q["pos"] for q in json.loads(read(said[0]["pair"]))["pairs"]}; tabs = review.get_by_role("button", name=re.compile(r"^Both polarities \(\d+\)")); expect(tabs).to_have_count(2); expect(tabs.first).to_have_text(f"Both polarities ({len(mutual)})")
            for tab, table, word, ion in ((tabs.first, 0, "Also in negative", r"\[M-H\].?, m/z \d+\.\d{4}, RT \d+\.\d\d\smin"), (tabs.last, 1, "Also in positive", r"\[M\+H\].?, m/z \d+\.\d{4}, RT \d+\.\d\d\smin")):
                tab.click(); row = review.locator(".flow-table").nth(table).locator("tbody tr").first; expect(row).to_contain_text(word); row.get_by_role("button").first.click(); review.locator(".flow-inspector").get_by_role("button", name="All details").click()
                one = review.locator(".flow-one"); one.locator("summary", has_text="Both polarities").click(); expect(one.locator("li").filter(has_text=re.compile(ion)).first).to_be_visible(); pg.keyboard.press("Escape"); expect(one).to_have_count(0)
            review.get_by_role("tab", name=re.compile("^Export")).click()
            with pg.expect_download() as got: review.get_by_role("button", name="Save both polarities (CSV)").click()
            assert Path(got.value.path()).read_text(encoding="utf-8") == read(said[0]["csv"])
        step("a row says where the other polarity shows its compound, and Export has the pairs of the CLI", pairs)
        def off():
            again.first.click(); card.click(); expect(tick).to_be_checked(); tick.uncheck(); expect(card).not_to_contain_text("regulatory lists"); expect(start).to_be_enabled(); start.click()
            expect(review.get_by_role("button", name=re.compile(r"^With a name \([1-9]"))).to_be_visible(timeout=90000); expect(review.get_by_role("button", name=re.compile("^On lists"))).to_have_count(0); assert "reg" not in json.loads(read("g1/run/prov.json"))["activity"]
        step("cleared, the lists leave the run and the names stay", off)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
