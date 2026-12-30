"""«Integrate peaks in all selected files» with damaged files (#7217): the site never answers «no peaks» for a file it could not read. Invented mzML files: one
with a peak, one cut inside its traces, one with an empty run, one with a flat signal and a text renamed. `api/manauto` is the bytes of `mzlab-cli peak table
--auto` for the same files, the text is refused while it is opened, and the notice of the action names the file read only in part.
Needs the site and the .wasm (python3 tools/prepara_sito.py) and cargo for the CLI. Run from the repo root: python3 tests_e2e/e2e_damaged_auto.py"""
# covers: mzlab/web/rust-bridge-info.js, mzlab/web/integra-tutti.js, crates/mzlab-core/src/manint_auto.rs, crates/mzlab-cli/src/manual_table_read.rs
import base64, math, os, shutil, struct, subprocess, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from cli_cmd import cli_command

step = steps = Steps()

if not shutil.which("cargo"):
    print("SKIP cargo is needed for mzlab-cli peak table"); sys.exit(0)
CLI = cli_command()

def array(values, accession, unit=""):
    b = base64.b64encode(struct.pack(f"<{len(values)}d", *values)).decode()
    return (f'<binaryDataArray encodedLength="{len(b)}"><cvParam accession="MS:1000523"/><cvParam accession="MS:1000576"/>'
            f'<cvParam accession="{accession}"{unit}/><binary>{b}</binary></binaryDataArray>')

def mzml(heights):
    """An mzML with one transition per height: 300 points in 3 min, a peak of that height at 1.5 min."""
    out = ""
    for i, h in enumerate(heights):
        t = [0.01 * k for k in range(300)]
        y = [h * math.exp(-0.5 * ((k - 150) / 6) ** 2) for k in range(300)]
        out += (f'<chromatogram index="{i}" id="SRM SIC Q1=300.1 Q3={100.1 + i} sample=1" defaultArrayLength="300"><cvParam accession="MS:1001473"/>'
                f'<binaryDataArrayList count="2">{array(t, "MS:1000595", chr(32) + "unitAccession=" + chr(34) + "UO:0000031" + chr(34))}{array(y, "MS:1000515")}</binaryDataArrayList></chromatogram>')
    traces = f'<chromatogramList count="{len(heights)}">{out}</chromatogramList>' if heights else ""
    return f'<?xml version="1.0"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r">{traces}</run></mzML>\n'.encode()

D = Path(tempfile.mkdtemp(prefix="damaged_auto_"))
good = mzml([9e3, 4e3])
part = mzml([8e3, 5e3])
FILES = {"good": good, "part": part[:len(part) - 3000], "cut": good[:2000], "flat": mzml([0, 0]), "none": mzml([])}      # part: the first trace is whole, the second is cut
for n, b in FILES.items(): (D / f"{n}.mzML").write_bytes(b)
(D / "bad.mzML").write_bytes(b"a note about an mzML, not an mzML\n")

def cli(names):
    r = subprocess.run(CLI + ["peak", "table", *[str(D / f"{n}.mzML") for n in names], "--auto"], cwd=ROOT, capture_output=True, encoding="utf-8")
    return r.returncode, r.stdout.strip()

r = Run(port=free_port(), wd=str(D / "wd"))
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.evaluate("""() => {
            window.failures = [];
            window.addEventListener("mzlab-load-failed", ({detail: {name}}) => failures.push([name, MZLAB_LOADFAIL.has(name)]));
        }""")
        stage(pg, [D / f"{n}.mzML" for n in FILES]); loaded(pg)
        names = lambda: pg.evaluate("E.files.map(f => f.file.replace(/\\.mzML$/, ''))")
        def site(ns):
            order = names(); ks = ",".join(str(order.index(n)) for n in ns)
            return pg.evaluate("ks => fetch(`api/manauto?k=${ks}&p={}`).then(r => r.text())", ks)
        def silent():
            assert set(names()) == {"good", "part", "flat"}, names()
            wait_for_js(pg, "document.body.innerText.includes(I18N.t('files.drop.nothing'))")
            text = pg.inner_text("body")
            assert "cut.mzML" in text and "none.mzML" in text, text[:900]
        step("a file with nothing that can be read is named in the notice of the loading, not left out in silence", silent)
        def summary():
            assert sorted(pg.evaluate("window.failures")) == [["cut.mzML", True], ["none.mzML", True]]
            rows = pg.locator("#flist .cvsum")
            assert rows.locator("li[data-cvrow]").evaluate_all("els => els.map(e => e.dataset.cvrow)") == ["part.mzML"], rows.all_text_contents()
            assert rows.locator("li[data-cvend=done][data-cvmiss]").count() == 1
            assert pg.evaluate("CONVROWS.rows.map(r => r.name).sort()") == ["flat.mzML", "good.mzML", "part.mzML"]
        step("the loading summary excludes rejected files and keeps the recoverable file as a partial read", summary)
        def parity():
            for ns, code in ((["good", "flat"], 0), (["flat"], 0), (["good", "part", "flat"], 3)):
                got, (rc, want) = site(ns), cli(ns)
                assert rc == code, (ns, rc)
                assert got == want, (ns, got, want)
                assert ('"partial"' in got) == (code == 3), (ns, got)
            for n in ("cut", "none"): assert cli([n])[0] == 3, n
        step("api/manauto is the answer of the CLI: the file read in part is named, the flat one is a sample without peaks", parity)
        def notice():
            pg.evaluate("(() => { const show = ['good', 'part']; E.browse = false; E.files.forEach(f => { f.vis = show.includes(f.file.replace(/\\.mzML$/, '')); }); })()")
            open_first(pg); pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
            pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
            wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === 2; })()", timeout=60000)
            pg.evaluate("loadScript('m:integra-tutti.js').then(() => INTTUTTI.runFiles(E.panels.find(q => q.type === 'mrm' && q._a)))")
            wait_for_js(pg, "/peaks in 2 files/.test(document.getElementById('manint-live')?.textContent || '')", timeout=90000)
            live = pg.evaluate("document.getElementById('manint-live').textContent")
            assert pg.evaluate("I18N.t('canali.manint.auto.partial', { files: E.files.find(f => f.file === 'part.mzML').label })") in live, live
        step("the notice of the action names the file read only in part", notice)
        def refused():
            pg.click("#addf"); pg.set_input_files("#pick", [str(D / "bad.mzML")])
            wait_for_js(pg, "/bad\\.mzML/.test(document.body.innerText) && /does not look like an mzML/.test(document.body.innerText)", timeout=60000)
            assert "bad" not in names(), names()
            assert pg.evaluate("window.failures.at(-1)") == ["bad.mzML", True]
        step("a text renamed is refused with its name", refused)
        def retry():
            pg.evaluate("""() => {
                const send = window.fetch;
                window.fetch = function(url, options) {
                    if (url === "api/upload?name=bad.mzML") window.beforeRetry = [...MZLAB_LOADFAIL].sort();
                    return send.call(this, url, options);
                };
            }""")
            pg.set_input_files("#pick", {"name": "bad.mzML", "mimeType": "application/xml", "buffer": good})
            wait_for_js(pg, "E.files.some(f => f.file === 'bad.mzML')")
            assert pg.evaluate("window.beforeRetry") == ["cut.mzML", "none.mzML"]
            assert pg.evaluate("!MZLAB_LOADFAIL.has('bad.mzML') && window.failures.length === 3")
        step("a retry clears only its own failure before the upload begins", retry)
finally:
    r.close(); shutil.rmtree(D, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
r.report() if bad else None
sys.exit(1 if bad else 0)
