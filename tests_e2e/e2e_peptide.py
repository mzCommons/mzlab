"""The «Peptide» window (dialog #refdlg, mzlab/web/peptide.js) on invented peptides, light and dark, desktop and tablet:
- the masses and the ladder of fragments of a peptide with a known site, with the numbers of the engine;
- an unknown site: the form is chosen, the fragments of some forms only are bold and change with the form;
- a text that cannot be read says why, empties the result and disables Copy and CSV;
- the CSV is the one of `mzlab-cli ion peptide --format csv` (tests/data/peptide/route.json);
- it opens from Search with no file, and from the Formulas menu with a high-resolution one;
- the window never scrolls sideways: a wide table scrolls in its own region, which the keyboard reaches."""
# covers: mzlab/web/peptide.js, mzlab/web/tables.js, mzlab/web/barra.js
import json, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = Steps()
FIXTURE = json.load(open(os.path.join(ROOT, "tests/data/peptide/route.json"), encoding="utf-8"))["cases"]
def fill(pg, seq, **more):
    pg.fill("#pep-seq", seq)
    for k, v in more.items(): (pg.select_option if k == "frag" else pg.fill)(f'#refbody [data-k="{k}"]', v)
def open_window(pg):
    pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in:focus"); pg.fill("#pal-in", "peptide")
    pg.locator("#pal-l .pal-t").get_by_text("Peptide", exact=True).click(); wait_for_js(pg, "document.querySelectorAll('#pep-ions tbody tr').length > 0")
def known_site(pg):
    open_window(pg); fill(pg, "SAGTEK", z="1", frag="cid")
    wait_for_js(pg, "document.querySelectorAll('#pep-ions tbody tr').length === 6")
    head = pg.evaluate("[...document.querySelectorAll('#pep-ions thead th')].map(e=>e.textContent)"); assert head == ["#", "b", "Residue", "y", "#"], head
    want = next(json.loads(c["answer"]) for c in FIXTURE if c["request"] == '{"seq":"SAGTEK"}')
    assert f'{want["molecules"][0]["mass"]:.4f}' in pg.inner_text("#pep-out"), pg.inner_text("#pep-out")[:200]
    shown = pg.evaluate("[...document.querySelectorAll('#pep-ions tbody tr')].map(r=>[...r.children].map(c=>c.textContent))")
    for i in want["fragments"]["ions"]:
        if i["series"] == "b": assert shown[i["number"] - 1][1] == f'{i["mz"]:.4f}', i
        if i["series"] == "y": assert shown[6 - i["number"]][3] == f'{i["mz"]:.4f}', i
    assert pg.locator("#pep-form").count() == 0
def unknown_site(pg):
    fill(pg, "[Phospho]?SAGTEYK", z="3", frag="hcd"); wait_for_js(pg, "document.querySelectorAll('#pep-form option').length === 3")
    bold = "[...document.querySelectorAll('#pep-ions td b')].map(e=>e.textContent)"; a = pg.evaluate(bold); assert a
    assert pg.inner_text("#pep-ions tbody tr:nth-child(1) .pep-r") == "S Phospho"
    pg.select_option("#pep-form", "2"); b = pg.evaluate(bold); assert b and a != b, (a[:3], b[:3])
    assert pg.inner_text("#pep-ions tbody tr:nth-child(6) .pep-r") == "Y Phospho" and pg.evaluate("document.activeElement.id") == "pep-form"
def invalid_csv(pg):
    messages, files = pg.evaluate("""async () => {
        const {fetch, toast, saveBlob} = window, messages = [], files = [];
        window.toast = message => messages.push(message);
        window.saveBlob = (_, name) => files.push(name);
        try {
            for (const [status, body] of [[200, "<html>Unavailable</html>"], [206, "series,number,charge,loss,mz,forms\\n"], [200, ""]]) {
                window.fetch = async () => new Response(body, {status});
                await document.querySelector("#pep-csv").onclick();
            }
            return [messages, files];
        } finally { Object.assign(window, {fetch, toast, saveBlob}); }
    }""")
    assert not files, files
    assert messages == ["Could not save the peptide CSV. Try again."] * 3, messages
def csv_of_the_cli(pg):
    with pg.expect_download() as d: pg.click("#pep-csv")
    want = next(c["answer"] for c in FIXTURE if '"csv"' in c["request"])
    assert d.value.suggested_filename == "peptide-SAGTEYK.csv", d.value.suggested_filename
    assert open(d.value.path(), encoding="utf-8").read() == want
def refusal(pg):
    fill(pg, "SAG[Nosuch]K"); wait_for_js(pg, "document.querySelector('#pep-msg').textContent.includes('Nosuch')")
    s = pg.evaluate("[document.querySelector('#pep-out').textContent, document.querySelector('#pep-csv').disabled, document.querySelector('#pep-copy').disabled, document.querySelector('#pep-seq').getAttribute('aria-invalid')]")
    assert s == ["", True, True, "true"], s
    fill(pg, "SAGK"); wait_for_js(pg, "!document.querySelector('#pep-msg').textContent && !document.querySelector('#pep-csv').disabled && !document.querySelector('#pep-seq').hasAttribute('aria-invalid')")
def fits(pg, w, h, th):
    pg.set_viewport_size({"width": w, "height": h}); pg.evaluate(f"document.documentElement.setAttribute('data-theme','{th}')")
    fill(pg, "[Acetyl]-SAGM[Oxidation]TS[Phospho]EYKLMNPQR", z="4", frag="all"); wait_for_js(pg, "document.querySelectorAll('#pep-ions tbody tr').length === 15")
    s = pg.evaluate("(()=>{const d=document.querySelector('#refdlg'),b=document.querySelector('#refbody'),r=document.querySelector('#pep-scroll');return [d.scrollWidth-d.clientWidth,b.scrollWidth-b.clientWidth,r.scrollWidth>r.clientWidth,r.tabIndex,d.getBoundingClientRect().right<=innerWidth]})()")
    assert s[0] <= 1 and s[1] <= 1 and s[2:] == [True, 0, True], (w, h, s)
    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/pep-{w}-{th}.png")
def formulas_menu(pg):
    """With a high-resolution file the entry is after the isotopes; it leaves the last tool of the split button as it was."""
    pg.keyboard.press("Escape"); pg.set_viewport_size({"width": 1440, "height": 900}); load(pg, [synth("peptide") / "HR_DDA-Exploris-t30.mzML"], 4000, 2); ready(pg)
    main = "document.querySelector('[data-cmd-main=form]').title"; before = pg.evaluate(main)
    pg.click("[data-cmd-car=form]"); assert pg.locator("#stmenu [role^=menuitem]").evaluate_all("b=>b.map(e=>e.dataset.cmd)") == ["cmp", "iso", "pep", "psea", "prot", "pdia"]
    pg.click("#stmenu [data-cmd=pep]"); wait_for_js(pg, "document.querySelector('#refdlg').open && document.querySelectorAll('#pep-ions tbody tr').length > 0")
    assert pg.evaluate(main) == before
r = Run(port=8985, wd="/tmp/wd_peptide")
try:
    with sync_playwright() as p:
        pg = r.page(p, device_scale_factor=1); ready(pg)
        steps("known site: mass and ladder of the engine", lambda: known_site(pg))
        steps("unknown site: forms, bold fragments, focus kept", lambda: unknown_site(pg))
        steps("CSV rejects HTML, partial and empty responses", lambda: invalid_csv(pg))
        steps("CSV: the bytes of the command", lambda: csv_of_the_cli(pg))
        steps("a text that is not read", lambda: refusal(pg))
        for w, h, th in ((1440, 900, "light"), (1280, 800, "dark"), (1024, 768, "light"), (768, 1024, "dark")):
            steps(f"{w}x{h} {th}: only the table scrolls sideways", lambda w=w, h=h, th=th: fits(pg, w, h, th))
        steps("Formulas menu with a high-resolution file", lambda: formulas_menu(pg))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
