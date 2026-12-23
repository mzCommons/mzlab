"""SIM ions in the card «Manual integrations» (synthetic SIM mzML, no laboratory data): two ions whose windows have the same name are one compound, so the
switch «Ion ratio» judges them against the standards as it does for two transitions; an ion with another name has no ratio. In a sample whose peak comes later the
window keeps its edges and the column «Cut» says how much of the peak it leaves out. The table is the bytes of `mzlab-cli peak table`.
Needs the site and the .wasm (python3 tools/prepara_sito.py) and cargo for the CLI. Run from the repo root: python3 tests_e2e/e2e_sim_ratio.py"""
# covers: mzlab/web/integrazioni-manuali.js, crates/mzlab-core/src/manint_simratio.rs, crates/mzlab-core/src/manint_follow.rs
import base64, json, math, os, shutil, struct, subprocess, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from cli_cmd import cli_command

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

if not shutil.which("cargo"):
    print("SKIP cargo is needed for mzlab-cli peak table"); sys.exit(0)
D = Path(tempfile.mkdtemp(prefix="simratio_"))
CLI = cli_command()
cli = lambda *a: subprocess.run(CLI + [str(x) for x in a], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout
throw = lambda m: (_ for _ in ()).throw(AssertionError(m))
need = lambda c, m: c or throw(m)

T = [i * 0.02 for i in range(300)]
b64 = lambda v: base64.b64encode(struct.pack("<%dd" % len(v), *v)).decode()
arr = lambda acc, v: (f'<binaryDataArray encodedLength="1"><cvParam accession="MS:1000523" name="64-bit float"/><cvParam accession="{acc}" name="x"/>'
                      f'<binary>{b64(v)}</binary></binaryDataArray>')
IONS = [256.1, 258.1, 290.1]
def mzml(name, at, *heights):
    chrom = lambda i, mz, h: (f'<chromatogram index="{i}" id="SIM SIC Q1={mz} sample=1 period=1 experiment=1 transition={i}" defaultArrayLength="{len(T)}"><cvParam accession="MS:1001472" name="x"/>'
                              f'<binaryDataArrayList count="2">{arr("MS:1000595", T)}{arr("MS:1000515", [50.0 + h * math.exp(-(((t - at) / 0.12) ** 2)) for t in T])}</binaryDataArrayList></chromatogram>')
    (D / name).write_text(f'<mzML><run><chromatogramList count="3">{"".join(chrom(i, mz, h) for i, (mz, h) in enumerate(zip(IONS, heights)))}</chromatogramList></run></mzML>')
FILES = [("std1.mzML", 3.0, 1.0e4, 5.0e3, 4.0e3), ("std2.mzML", 3.0, 2.0e4, 1.0e4, 8.0e3), ("late.mzML", 3.1, 1.5e4, 7.5e3, 6.0e3), ("off.mzML", 3.0, 1.5e4, 1.4e4, 6.0e3)]
for f in FILES: mzml(*f)

ROWS = "[...document.querySelectorAll('#manint tbody tr')].map(r => [...r.children].map(c => c.textContent))"
HEADS = "[...document.querySelectorAll('#manint thead th')].map(c => c.textContent)"
r = Run(port=8896, wd="/tmp/wd_sim_ratio")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / f[0] for f in FILES]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 4", timeout=120000)
        open_first(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        pg.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
        wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === E.files.length; })()", timeout=60000)
        # one named window per ion on the first standard: the engine applies it to the other files
        INTEG = """([tr, name]) => { const p = E.panels.find(q => q.type === 'mrm' && q._a), f = E.files.find(x => x.file.startsWith('std1.'));
          addInt(p, p._a.sr.filter(x => x.k === f.k)[tr], 2.8, 3.2, false); p.ints[p.ints.length - 1].nm = name; draw(p); }"""      # the drawing brings the card up to date
        for x in ([0, "Congener 28 quant"], [1, "Congener 28"], [2, "Congener 52"]): pg.evaluate(INTEG, x)
        wait_for_js(pg, "document.querySelectorAll('#manint tbody tr').length === 12", timeout=60000)
        pg.check('#manint input[data-opt=ir]')
        wait_for_js(pg, "MANINT.state().csv.split('\\n')[0].includes('ion_ratio_eu') && document.querySelectorAll('#manint tbody tr').length === 12", timeout=60000)
        lab = lambda k: pg.evaluate("k => I18N.t(k)", k)
        def column(key):
            """The shown cells of a column that hold something: {(ion, sample): text}."""
            heads, rows = pg.evaluate(HEADS), pg.evaluate(ROWS)
            c, s, i = (heads.index(lab("canali.manint.h." + k)) for k in ("channel", "sample", key))
            return {(x[c], x[s]): x[i] for x in rows if x[i]}
        def ratio():
            ok, bad = lab("canali.manint.ir.pass"), lab("canali.manint.ir.fail")
            got = column("irEu")
            need(got == {("258.1", "std1"): ok, ("258.1", "std2"): ok, ("258.1", "late"): ok, ("258.1", "off"): bad}, got)
        step("two SIM ions with the same window name are judged against the standards, a third name has no ratio", ratio)
        def cut():
            got = column("cut")
            need({k[1] for k in got} == {"late"} and len(got) == 3 and all(10 <= int(v) < 60 for v in got.values()), got)
            tip = pg.evaluate("h => [...document.querySelectorAll('#manint thead th')].find(c => c.textContent === h).title", lab("canali.manint.h.cut"))
            need(tip == lab("canali.manint.h.cut.tip"), tip)
        step("the sample whose peak comes later says how much of it the window leaves out", cut)
        def parity():
            st = pg.evaluate("MANINT.state()")
            w, tm, roles = D / "windows.json", D / "times.json", D / "roles.json"
            w.write_text(st["windows"]); tm.write_text(json.dumps(st["times"])); roles.write_text(json.dumps({"std1": "std", "std2": "std", "late": "sample", "off": "sample"}))
            c = cli("peak", "table", *[D / n for n in st["names"]], "--windows", w, "--times", tm, "--columns", "ionratio", "--roles", roles)
            need(st["csv"] == c, "the table is the bytes of mzlab-cli peak table: " + str([(a, b) for a, b in zip(st["csv"].split("\n"), c.split("\n")) if a != b][:2]))
        step("the table is the bytes of mzlab-cli peak table", parity)
        if os.environ.get("MZLAB_SHOT"): pg.locator("#manint").screenshot(path=os.environ["MZLAB_SHOT"])
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
sys.exit(1 if any(s.startswith("FAIL") for _, s in steps) else 0)
