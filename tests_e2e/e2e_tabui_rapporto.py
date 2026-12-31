"""Tabui printable report with the transformation products (TP_Mine/js/38_feature_export.js `reportHtml`, TP_Mine/js/39_tp_report.js): the section «Transformation products» (products, formed and not
explained), one SVG time course per product with its data table right below, the provenance, one file with no script or external URL, English, no bare «formula», and axe-core without serious
violations. The session is a fake with a `tptab/1` of the shape the engine writes (the numbers of the report are checked against it, 3 rows). MZLAB_PIPE_SITE reuses a built site.
Run from the repo root: python3 tests_e2e/e2e_tabui_rapporto.py"""
# covers: TP_Mine/js/38_feature_export.js, TP_Mine/js/39_tp_report.js
import json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402  (patches wait_for_function for the CSP)
from lib import open_mzfinder, one_load, Steps  # noqa: E402
from lib import axe_path  # noqa: E402

step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="tabui_rapporto_"))
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
if not reuse: subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True, capture_output=True)
else:
    for d in ("files", "js"):
        for f in (ROOT / "TP_Mine" / d).glob("*"): shutil.copy2(f, site / "static" / "mzfinder" / f.name)
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(50):
    try: __import__("urllib.request").request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: __import__("threading").Event().wait(0.2)
AXE = axe_path()
TIMES = [0, 5, 15, 30, 60]
TPTAB = {"schema": "tptab/1", "parent": 1, "times": TIMES, "controls": {"t0": 1, "blank": 1}, "scale": {"structure": True, "ms2": False}, "rows": [
    {"row": 0, "id": 1, "mz": 273.1234, "rt": 5.12, "status": 4, "kinship": 0, "via": 0, "notes": 0, "n_det": 5, "max_area": 1.5e6, "max_height": 1e5, "tmax": 0, "in_t0": True, "in_blank": False, "series": [1.5e6, 1.2e6, 8e5, 4e5, 1e5]},
    {"row": 1, "id": 2, "mz": 289.1183, "rt": 4.4, "status": 0, "kinship": 3, "via": 1, "notes": 32, "n_det": 4, "max_area": 4.2e5, "max_height": 5e4, "tmax": 30, "in_t0": False, "in_blank": False, "series": [0, 1e5, 3e5, 4.2e5, 2e5]},
    {"row": 2, "id": 3, "mz": 305.113, "rt": 3.9, "status": 0, "kinship": 2, "via": 9, "notes": 0, "n_det": 3, "max_area": 2.1e5, "max_height": 3e4, "tmax": 60, "in_t0": False, "in_blank": False, "series": [0, None, 5e4, 1e5, 2.1e5]},
    {"row": 3, "id": 4, "mz": 311.2, "rt": 6.0, "status": 3, "kinship": 0, "via": 0, "notes": 2, "n_det": 3, "max_area": 9e4, "max_height": 1e4, "tmax": 15, "in_t0": False, "in_blank": False, "series": [0, 0, 9e4, 5e4, 1e4]},
    {"row": 4, "id": 5, "mz": 321.3, "rt": 7.0, "status": 0, "kinship": 4, "via": 2, "notes": 0, "n_det": 5, "max_area": 7e5, "max_height": 8e4, "tmax": 15, "in_t0": False, "in_blank": False, "series": [0, 3e5, 7e5, 5e5, 2e5]}]}
BUILD = """([tp, times]) => {
  const rows = [["id", "mz", "rt"], [1], [2], [3], [4]];                      // the view keeps the ids 1-4: the row 5 is out
  const session = { rows: async spec => (/"ms2"/.test(spec) ? [["id", "mz", "rt"], [3]] : rows), tpTable: async () => tp, report: async () => ({}),   // only the row 3 has an MS2
    interp: async id => ({ change: { neutral_formula: "C10H12N2O" + id, ion_formula: "C10H13N2O" + id } }) };
  return window.TPREPORT.collect({ session, spec: () => "", names: ["a", "b", "c", "d", "e"], tpInfo: id => ({ level: id === 2 ? "3" : null, pred: id === 2 ? 2 : null }) }).then(d => {
    const r = { crate: "9.9.9", table_sha256: "a".repeat(64), samples_sha256: "b".repeat(64), rows: 5, file: 5, cells: { detected: 1, targeted: 0, filled: 0, absent: 0 }, view: null,
      qc: { file: [], groups: [], standard_cv: null } };
    return window.PIPEX.reportHtml(r, ["a", "b", "c", "d", "e"], { tp: d, provenance: { profile: "small", recipe_sha256: "c".repeat(64), rules: "regole_tp v3", inputs: [{ name: "a.mzML", sha256: "d".repeat(64) }] } });
  });
}"""
BUILD_NO_PRED_ION = """([tp, times]) => {
  const rows = [["id", "mz", "rt"], [1], [2], [3], [4]];
  const session = { rows: async () => rows, tpTable: async () => tp, report: async () => ({}),
    interp: async id => ({ change: { neutral_formula: "C10H12N2O" + id } }) };
  return window.TPREPORT.collect({ session, spec: () => "", names: ["a", "b", "c", "d", "e"], tpInfo: id => ({ level: id === 2 ? "3" : null, pred: null }) }).then(d => {
    const r = { crate: "9.9.9", table_sha256: "a".repeat(64), samples_sha256: "b".repeat(64), rows: 5, file: 5, cells: { detected: 1, targeted: 0, filled: 0, absent: 0 }, view: null,
      qc: { file: [], groups: [], standard_cv: null } };
    return window.PIPEX.reportHtml(r, ["a", "b", "c", "d", "e"], { tp: d, provenance: { profile: "small", recipe_sha256: "c".repeat(64), rules: "regole_tp v3", inputs: [{ name: "a.mzML", sha256: "d".repeat(64) }] } });
  });
}"""
html = ""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce"); pg = ctx.new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
        pg.evaluate("() => { const l = document.getElementById('loading'); if (l && /engine/i.test(l.innerText)) l.remove(); }")
        pg.wait_for_function("typeof window.PIPEX === 'object' && typeof window.TPREPORT === 'object'", timeout=120000)
        html = pg.evaluate(BUILD, [TPTAB, TIMES])

        def section():
            assert "<h2>Transformation products</h2>" in html and "<h3>Formed, not explained</h3>" in html and "<h3>Products</h3>" in html
            assert re.search(r"<td>289\.1183</td>", html) and "<td>Prev. 2</td>" in html and "<td>L3</td>" in html, html[html.find("Products"):][:600]
            assert ">Ion formula</th>" in html and ">Prev. N</th>" in html
        step("the section Transformation products has the products and the formed-not-explained list", section)
        def ms2_share():
            assert "<p>1 of 2 products have an MS2 spectrum linked.</p>" in html, html[html.find("Transformation products"):][:500]     # the products 2 and 3 are in the view, only 3 has an MS2
        step("the section says how many products have an MS2", ms2_share)
        def scale_line():
            assert "Score weights: with the structure of the parent, without its MS2." in html and "not a probability" in html
            old = json.loads(json.dumps(TPTAB)); del old["scale"]
            assert "Score weights: not recorded in this file." in pg.evaluate(BUILD, [old, TIMES]), "a file without the key says so"
        step("the section names the set of weights, or says it is not recorded", scale_line)


        def paper_fit():
            q = b.new_page(viewport={"width": 718, "height": 1000})      # the text width of an A4 sheet
            q.set_content(html.replace("a, b, c, d, e.", "a_long_file_name_with_no_space_" * 6 + ".").replace("a.mzML", "a_long_file_name_with_no_space_" * 6 + ".mzML")); q.emulate_media(media="print")
            assert "no_space_a_long" in q.inner_text("body") and q.evaluate("document.documentElement.scrollWidth <= innerWidth"), "a long file name pushes the page wider than the paper"
            split = q.evaluate("""() => [...document.querySelectorAll('td:not(:first-child)')].filter(e => { if (!/^[\\w.+]+$/.test(e.textContent) || e.querySelector('code')) return false;
              const g = document.createRange(); g.selectNodeContents(e); return g.getClientRects().length > 1; }).map(e => e.textContent)""")
            assert not split, f"a number or a word is split over two lines: {split[:5]}"
            q.close()
        step("a long file name stays inside the printed page", paper_fit)

        def conditional_columns():
            html_bare = pg.evaluate(BUILD_NO_PRED_ION, [TPTAB, TIMES])
            assert "Ion formula" not in html_bare and "Prev. N" not in html_bare
            assert ">Neutral formula</th>" in html_bare and "<td>C10H12N2O2</td>" in html_bare
            assert not re.search(r"(?<![A-Za-z] )(?<!Neutral )(?<!Ion )(?<!\[M\+H\]\+ )\bformula\b", re.sub(r"<[^>]*>", " ", html_bare).replace("Neutral formula", "")), "bare formula in html_bare"
        step("columns Ion formula and Prev. N appear only when provided", conditional_columns)

        def half_lives():
            tp = json.loads(json.dumps(TPTAB)); tp["rows"][1]["tmax_over_half_life"] = {"series": [], "n": 2, "n_still_rising": 1, "median": 1.8, "min": 0.9, "max": 2.7, "at_least": ["median", "max"]}
            got = pg.evaluate(BUILD, [tp, TIMES])
            assert ">Maximum (parent half-lives)</th>" in got and "<td>≥ 1.8 (0.9 to ≥ 2.7, n = 2)</td>" in got
            assert "parent half-lives" not in html
        step("the time of the maximum over the half-life of the parent has a column only when it is known", half_lives)

        def numbers():
            for r in TPTAB["rows"][1:4]:
                if r["id"] == 4: assert f"<td>{r['mz']}</td>" in html and f"<td>{r['n_det']}</td>" in html and "<td>9.00e+4</td>" in html
                else: assert f"<td>{r['mz']}</td>" in html and f"<td>{r['rt']}</td>" in html, r
            assert "<td>C10H12N2O2</td>" in html and "<td>C10H13N2O2</td>" in html
            assert "<td>321.3</td>" not in html                                   # the row outside the view is not in the report
        step("the numbers of 3 rows are those of tptab/1 (and a row outside the view is absent)", numbers)

        def charts():
            svgs = len(re.findall(r"<svg\b", html)); assert svgs == 2, svgs
            assert len(re.findall(r"</svg><table>", html)) == svgs, "every svg is followed by its table"
            assert "1.00e+5" in html and "Time (min)" in html
            assert html.count("<td>not measured</td>") == 1, "a file that did not measure the product says so"
            # product 3 has no value at the second time: its line starts again at the third (the lone first point is a dot)
            lines = re.findall(r'<polyline points="([^"]+)"', html); assert [len(x.split()) for x in lines] == [5, 3], lines
        step("each chart is an SVG followed by its data table", charts)

        def prov():
            for t in ("mzlab-feat", "9.9.9", "regole_tp v3", "Recipe SHA-256", "c" * 64, "a" * 64, "b" * 64, "d" * 64, "Profile"): assert t in html, t
        step("provenance: versions, recipe, table, samples and inputs", prov)

        def one_file():
            assert "<script" not in html.lower() and not re.search(r"(?:src|href)=|https?://|url\(", html), re.findall(r"(?:src|href)=|https?://|url\(", html)
            assert '<html lang="en">' in html and re.findall(r"<h([1-3])>", html)[:2] == ["1", "2"]
            assert not re.search(r"(?<![A-Za-z] )(?<!Neutral )(?<!Ion )(?<!\[M\+H\]\+ )\bformula\b", re.sub(r"<[^>]*>", " ", html).replace("Neutral formula", "").replace("Ion formula", "")), "bare formula"
        step("one file: no script, no external URL, English, no bare formula", one_file)

        def axe():
            if not AXE: return
            page2 = ctx.new_page(); page2.set_content(html); page2.add_script_tag(path=AXE)
            v = page2.evaluate("axe.run(document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact, v.nodes.length]))")
            assert not v, v
        step("axe-core without serious violations on the report", axe)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " :: " + s))
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
