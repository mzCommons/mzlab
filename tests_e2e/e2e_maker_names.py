"""The file list names the experiment as the instrument software does (`scan_names` of the Rust engine): the group header keeps the generic kind and
adds the maker's name («Full Scan · Q1 MS, EMS», «MS2 (Product Ion) · EPI»), its hover text lists them all, and in a group whose files the instrument
names differently each row shows its own name. QTRAP-like files are made here from the anonymous examples (a SCIEX `analyst scan type` userParam on
every spectrum); a Thermo example gives «Full ms». Needs the built site with the .wasm (python3 tools/prepara_sito.py)."""
# covers: mzlab/web/explore.js, crates/mzlab-core/src/scanname
import re, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port, wait_for_js, Steps

PORT = free_port()
SHOTS = Path(__import__("os").environ.get("MZLAB_SHOTS", "")) if __import__("os").environ.get("MZLAB_SHOTS") else None
bad = []
step = Steps(show=True, failed=bad)

if not (ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or its .wasm not built: python3 tools/prepara_sito.py")); sys.exit(1)

D = Path(tempfile.mkdtemp(prefix="maker_names_"))
EX = ROOT / "mzlab" / "web" / "esempi"
def qtrap(src, dst, ms1, ms2="EPI"):
    """An example with the SCIEX experiment of each spectrum named (the userParam the .wiff reader writes); no index, its offsets would be stale."""
    s = (EX / src).read_text(encoding="utf-8")
    s = s[s.index("<mzML"):s.index("</mzML>") + 7]
    s = re.sub(r'(<cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="(\d)"/>)', lambda m: m.group(1) + f'<userParam name="analyst scan type" value="{ms1 if m.group(2) == "1" else ms2}"/>', s)
    (D / dst).write_text('<?xml version="1.0" encoding="utf-8"?>\n' + s + "\n", encoding="utf-8")
    return D / dst
files = [qtrap("FullScan-0min.mzML", "Q1-0min.mzML", "Q1"), qtrap("FullScan-5min.mzML", "EMS-5min.mzML", "EMS"),
         qtrap("FullScan-10min.mzML", "EMS-10min.mzML", "EMS"), qtrap("MS2-15min.mzML", "EPI-15min.mzML", "EMS")]

srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):      # the server answers before the page is asked for
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: srv.poll() is None or sys.exit("server did not start"); threading.Event().wait(0.1)
HEADS = "[...document.querySelectorAll('#flst .fgh')].map(g => g.querySelector('span:not(.chv)').textContent + '|' + ((g.querySelector('.mk') || {}).textContent || '') + '|' + (g.title || ''))"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=__import__("os").environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=2 if SHOTS else 1); c.set_default_timeout(120000); pg = c.new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/")
        pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
        pg.set_input_files("#pick", [str(f) for f in files])
        pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(files)}", timeout=180000)
        pg.click("text=Load data"); pg.wait_for_function(f"E.files.length >= {len(files)} && document.querySelectorAll('#flst .fgh').length >= 2", timeout=120000)
        pg.evaluate("document.querySelectorAll('#flst .fgh[data-gt] .chv:not(.on)').forEach(c => c.click())"); wait_for_js(pg, "() => !document.querySelector('#flst .fgh[data-gt] .chv:not(.on)')")
        def engine():
            got = pg.evaluate("E.files.map(f => [f.file, f.kind, f.scan_names])")
            assert sorted(got) == sorted([["EMS-10min.mzML", "full", ["EMS"]], ["EMS-5min.mzML", "full", ["EMS"]], ["EPI-15min.mzML", "ms2", ["EPI"]], ["Q1-0min.mzML", "full", ["Q1 MS"]]]), got
        step("the engine names the experiment of every file", engine)
        def heads():
            h = pg.evaluate(HEADS)
            assert any(x.startswith("Full Scan|· Q1 MS, EMS|") and "Instrument name: Q1 MS, EMS" in x for x in h), h
            assert any(x.startswith("MS2 (Product Ion)|· EPI|") for x in h), h
        step("the group keeps the generic kind and adds the maker's names, all of them in its hover text", heads)
        def rows():
            t = pg.evaluate("[...document.querySelectorAll('#flst .fl[data-k]')].map(r => r.querySelector('.nm').textContent + '|' + ((r.querySelector('.fmeta .mk') || {}).textContent || ''))")
            assert sorted(t) == sorted(["Q1-0min|Q1 MS", "EMS-5min|EMS", "EMS-10min|EMS", "EPI-15min|"]), t
        step("a group the instrument names in two ways tags each row; a group of one name does not", rows)
        def shot():
            if SHOTS: SHOTS.mkdir(parents=True, exist_ok=True); pg.locator("#flst").screenshot(path=str(SHOTS / "lista.png"))
        step("screenshot (MZLAB_SHOTS)", shot)
        b.close()
finally:
    srv.terminate()
sys.exit(1 if bad else 0)
