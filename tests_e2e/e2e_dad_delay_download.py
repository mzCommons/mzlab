"""The UV detector delay of «Download .mzML» on the built site (Rust engine, `sciex` module): synthetic pairs of tools/wiff_dad_mrm.py. With only `nodad.wiff` (no UV trace)
the choice is not shown; with `daddelay.wiff` (MS peaks 0.15 min after the UV ones) it is, Off by default, and the saved file is the one of `mzlab-cli file convert` with no
option (Off changes no byte). Auto and typed minutes give the bytes of `file convert --dad-delay auto|MIN`, and the evidence the engine wrote (`mzLab dad delay`) is shown
under the choice; the sample without a UV trace keeps its file. Needs the site and the .wasm: python tools/build_site.py."""
# covers: mzlab/web/conv-dad.js, mzlab/web/conversione.js, mzlab/web/rust-nativo.js, mzlab/web/rust-nativo-pagina.js, mzlab/web/lang/en/conv.js
import os, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port, axe_path
from cli_cmd import cli_command

PORT = free_port()
errs, fails = [], []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: fails.append(name); print("  ", (name, "FAIL " + str(e)[:600]))

if not (ROOT / "site" / "index.html").exists() or not (ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or its .wasm not built: python tools/build_site.py")); sys.exit(0)

D = Path(tempfile.mkdtemp(prefix="daddelay_e2e_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_dad_mrm.py"), str(D)], check=True, capture_output=True)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(300000):      # wait for the server to listen (connection attempts, not a fixed pause)
    try: socket.create_connection(("127.0.0.1", PORT), timeout=0.2).close(); break
    except OSError: pass
INIT = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"


def cli(stem, *opts, ext="wiff"):
    """The mzML `mzlab-cli file convert` writes for OUT/<stem>.<ext> with `opts`."""
    out = D / ("cli_" + stem + "_" + "_".join(o.strip("-") for o in opts))
    r = subprocess.run([*cli_command(), "file", "convert", str(D / f"{stem}.{ext}"), "--out", str(out), "--workers", "1", *opts], capture_output=True, text=True, timeout=600)
    assert r.returncode == 0, (r.returncode, r.stderr[-400:])
    return (out / f"{stem}.mzML").read_bytes()


try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1500, "height": 1800}, accept_downloads=True); c.set_default_timeout(120000); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e)))); pg.add_init_script(INIT)
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)

        def table():
            for _ in range(12):      # the table shows when asked; a click while the file is still opening does nothing
                pg.click("#samptab")
                try: pg.wait_for_selector("#wtable:not([hidden])", timeout=5000); return
                except Exception: pass
            pg.wait_for_selector("#wtable:not([hidden])", timeout=5000)

        def download(name):
            with pg.expect_download(timeout=120000) as d: pg.evaluate("n => CONV.download(n)", name)
            return Path(d.value.path()).read_bytes()

        pg.set_input_files("#pick", [str(D / "nodad.wiff"), str(D / "nodad.wiff.scan")])
        pg.wait_for_function("document.querySelectorAll('#flist [data-dl]').length >= 1 && E.files.some(f => f && !f.gone)", timeout=120000)
        table(); pg.locator("#advconv summary").click()
        nodad = pg.evaluate("CONV.listed()[0]")
        def hidden_without_uv():
            assert pg.evaluate("!E.files.some(f => f && !f.gone && f.pda)"), "the sample has no UV trace"
            assert pg.locator("#cvdadk").count() == 0 or pg.locator("#cvdad").is_hidden(), "no UV trace: no choice"
        step("a sample without a UV trace: no delay choice", hidden_without_uv)

        pg.set_input_files("#pick", [str(D / "daddelay.wiff"), str(D / "daddelay.wiff.scan")])
        pg.wait_for_function("E.files.some(f => f && !f.gone && f.pda) && CONV.listed().length >= 2", timeout=120000)
        if pg.locator("#wtable:not([hidden])").count() == 0: table()
        if not pg.evaluate("document.getElementById('advconv').open"): pg.locator("#advconv summary").click()
        else: pg.evaluate("document.getElementById('advconv').dispatchEvent(new Event('toggle'))")
        pg.wait_for_function("!!window.CONVDAD", timeout=30000)
        dad = pg.evaluate("CONV.listed().find(n => CONVDAD.uv(n))")
        assert dad and dad != nodad and not pg.evaluate("n => CONVDAD.uv(n)", nodad), (dad, nodad)
        def shown_off():
            pg.wait_for_selector("#cvdadk", state="visible", timeout=30000)
            sel = pg.get_by_role("combobox", name="UV detector delay")
            assert sel.count() == 1 and sel.input_value() == "", "Off by default"
            box = sel.bounding_box(); assert box["width"] >= 24 and box["height"] >= 24, box
            assert pg.evaluate("CONV.dad") == ""
        step("a sample with a UV trace: the choice is there, Off by default", shown_off)
        step("Off: the file of `file convert` with no option, byte for byte", lambda: (lambda s: (s == cli("daddelay")) or (_ for _ in ()).throw(AssertionError("off differs")))(download(dad)))

        def auto():
            pg.select_option("#cvdadk", "auto")
            got = download(dad)
            assert got == cli("daddelay", "--dad-delay", "auto"), "auto differs from the CLI"
            assert b"mzLab dad delay" in got
            pg.wait_for_function("document.querySelectorAll('#cvdadlog li').length >= 1", timeout=30000)
            t = pg.eval_on_selector("#cvdadlog li:last-child", "e => e.textContent")
            assert "estimated" in t and "0.15" in t, t
            assert download(nodad) == cli("nodad"), "the sample without a UV trace keeps its file"
        step("Auto: the bytes of `--dad-delay auto`, the evidence shown; the sample without UV unchanged", auto)

        def minutes():
            pg.select_option("#cvdadk", "min")
            pg.wait_for_selector("#cvdadmin", state="visible")
            assert pg.evaluate("CONV.dad") == "", "no minutes typed: off"
            pg.fill("#cvdadmin", "-0.05")
            assert download(dad) == cli("daddelay", "--dad-delay", "-0.05"), "minutes differ from the CLI"
            t = pg.eval_on_selector("#cvdadlog li:last-child", "e => e.textContent")
            assert "-0.05" in t and "given" in t, t
        step("Minutes: the bytes of `--dad-delay -0.05`, the evidence says given", minutes)

        def spectra():
            pg.select_option("#cvdadk", "")
            pg.get_by_role("checkbox", name="Include DAD spectra").check()
            got = download(dad)
            assert b"MS:1000804" in got and got == cli("daddelay", "--set", "conv.dad=true"), "the UV spectra differ from the CLI"
            assert download(nodad) == cli("nodad"), "the sample without a UV trace keeps its file"
        step("Include DAD spectra: the bytes of `--set conv.dad=true`", spectra)

        def thermo():
            pg.set_input_files("#pick", str(ROOT / "tests" / "data" / "thermo_uv" / "uv_field.raw"))
            pg.wait_for_function("CONV.listed().some(n => /uv_field/.test(n))", timeout=120000)
            name = pg.evaluate("CONV.listed().find(n => /uv_field/.test(n))")
            got = download(name)
            shutil.copy(ROOT / "tests" / "data" / "thermo_uv" / "uv_field.raw", D)
            assert b"MS:1000804" in got and got == cli("uv_field", "--set", "conv.dad=true", ext="raw"), "the UV spectra of a .raw differ from the CLI"
            def advanced():      # a new file closes the table and its options
                if pg.locator("#wtable:not([hidden])").count() == 0: table()
                if not pg.evaluate("document.getElementById('advconv').open"): pg.locator("#advconv summary").click()
                pg.wait_for_selector("#cvuv", state="visible", timeout=30000)
            advanced(); assert pg.is_checked("#cvuv"), "the choice stays"
            pg.locator("#cvuv").uncheck()
            assert download(name) == cli("uv_field", ext="raw"), "without the choice the .raw keeps its file"
            advanced(); pg.select_option("#cvdadk", "min"); pg.fill("#cvdadmin", "0.05")
            assert download(name) == cli("uv_field", "--dad-delay", "0.05", ext="raw"), "the delay of a .raw that is set aside, not open, differs from the CLI"
        step("a Thermo .raw: its UV spectra too, and no byte more without the choice", thermo)

        def accessible():
            AXE = axe_path(); assert AXE, "axe-core not available (pip install axe-playwright-python)"
            pg.add_script_tag(path=AXE)
            v = pg.evaluate("""() => axe.run({include: [['#cvdad']]}, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21aa','wcag22aa','best-practice']}})
              .then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact) || v.id === 'list' || v.id === 'listitem').map(v => [v.id, v.impact, v.nodes.slice(0, 3).map(n => n.target.join(' '))]))""")
            assert not v, v
        step("the choice and its evidence pass axe", accessible)
        assert not errs, errs
        b.close()
finally:
    srv.terminate()
if fails: print("  ", ("summary", "FAIL " + ", ".join(fails)))
