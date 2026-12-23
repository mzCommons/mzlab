"""What a panel says must be readable, on a desktop and on a tablet, in the light and in the dark theme, with a synthetic high-resolution DDA file:
- the «Range» fields show their m/z hint whole, and the hint has 4.5:1 on its field;
- the note of an empty MS² panel is not faded like a switched-off button: 4.5:1 with every opacity above it counted;
- Esc gives the focus back to «Range»;
- the scan list in the 340 px side bar cuts no number, keeps its header on top of the rows and draws only the rows in sight.
Needs the site and the .wasm (python3 tools/prepara_sito.py)."""
# covers: mzlab/web/empty-hint.js, mzlab/web/banco-scans.js, mzlab/web/pannelli.js
import sys
from tempfile import TemporaryDirectory

from lib import Run, frames, free_port, ready, sync_playwright, wait_for_js
from lib_hr import ds, load, synth

RATIO = """const cx = document.createElement('canvas').getContext('2d', {willReadFrequently: true});
const rgba = s => { cx.clearRect(0, 0, 1, 1); cx.fillStyle = s; cx.fillRect(0, 0, 1, 1); return [...cx.getImageData(0, 0, 1, 1).data]; };
const lum = c => { const f = c.map(v => { v /= 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }); return .2126 * f[0] + .7152 * f[1] + .0722 * f[2]; };
const ratio = (ink, alpha, bg) => { const a = lum(ink.slice(0, 3).map((v, i) => v * alpha * ink[3] / 255 + bg[i] * (1 - alpha * ink[3] / 255))), b = lum(bg.slice(0, 3));
  return (Math.max(a, b) + .05) / (Math.min(a, b) + .05); };"""
HINTS = """els => { %s return els.map(e => { const s = getComputedStyle(e), h = getComputedStyle(e, '::placeholder'); cx.font = s.font;
  return { text: e.placeholder, need: cx.measureText(e.placeholder).width, room: e.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight),
    ratio: ratio(rgba(h.color), +h.opacity, rgba(s.backgroundColor)) }; }); }""" % RATIO
NOTE = """e => { %s let a = 1; for (let n = e; n; n = n.parentElement) a *= +getComputedStyle(n).opacity;
  return ratio(rgba(getComputedStyle(e).color), a, rgba(getComputedStyle(document.documentElement).getPropertyValue('--panel'))); }""" % RATIO
LIST = """l => { const rows = [...l.querySelectorAll('.r')], head = l.querySelector('thead').getBoundingClientRect(), at = document.elementFromPoint(head.left + 20, head.top + head.height / 2);
  return { rows: rows.length, wide: l.scrollWidth - l.clientWidth, head: !!at && !!at.closest('thead'),
    cut: rows.flatMap(r => [...r.children]).filter(c => c.scrollWidth > c.clientWidth + 1).map(c => c.innerText) }; }"""


def check(pg, touch):
    opener = pg.locator(".pnl.chrom [data-a=cpar]").first
    opener.focus()
    pg.keyboard.press("Enter")
    fields = pg.locator(".pnl.chrom .cpop input.mzf")
    fields.first.wait_for(state="visible")
    # a file opens with an MS² shown: the panel is emptied by hand, as after a scan with nothing fragmented nearby
    wait_for_js(pg, "E.panels.some(p => p.dda != null && p.sid != null)")
    pg.evaluate("(() => { const s = E.panels.find(p => p.dda != null); Object.assign(s, { sid: null, auto: false, r0: null, r1: null }); draw(s); })()")
    for theme in ("light", "dark"):
        pg.evaluate(f"document.documentElement.dataset.theme = '{theme}'")
        wait_for_js(pg, "!document.getAnimations().some(a => a.playState === 'running')")      # the colours change in a short transition
        for h in fields.evaluate_all(HINTS):
            assert h["text"] and h["need"] <= h["room"] + .5, (theme, "the hint is cut", h)
            assert h["ratio"] >= 4.5, (theme, "the hint is too faint", h)
        note = pg.locator(".pnl .eh-tx:visible").first
        got = note.evaluate(NOTE)
        assert got >= 4.5, (theme, "the note of the empty panel is too faint", got, note.inner_text())
    pg.keyboard.press("Escape")
    fields.first.wait_for(state="hidden")
    assert opener.evaluate("e => document.activeElement === e"), "Esc left the focus away from «Range»"
    if pg.viewport_size["width"] < 1100:
        return      # the list then covers the page: the side bar of 340 px exists only beside the panels
    pg.evaluate("setActive(E.panels.find(p => p.type === 'chrom')); BARRA.setTab('lst')")
    pg.wait_for_selector("#hri-list .r")
    ready(pg)
    box = pg.locator(".hri-list").first
    box.evaluate("l => { l.scrollTop += 700; }")
    frames(pg, 4)
    got = box.evaluate(LIST)
    total = pg.evaluate("Number(document.querySelector('.hri-list table').getAttribute('aria-rowcount'))")
    assert got["head"] and not got["cut"] and got["wide"] <= 0, got
    assert 0 < got["rows"] < 100 < total, (got, total)


with TemporaryDirectory() as tmp:
    src = synth("readable") / ds.HR_NAMES["exploris"]
    with sync_playwright() as pw:
        for width, height, touch in [(1440, 900, False), (1180, 820, True), (820, 1180, True)]:
            run = Run(port=free_port(), wd=f"{tmp}/{width}")
            try:
                page = run.page(pw, touch=touch, viewport={"width": width, "height": height})
                page.goto(f"http://127.0.0.1:{run.port}/")
                wait_for_js(page, "!!document.getElementById('pick')?.onchange")
                load(page, [src], wait=500, n=2)
                ready(page)
                check(page, touch)
                assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
                print("OK readable hints, notes and scan list", width, height)
            except Exception as e:
                print("FAIL", width, height, str(e)[:600])
                sys.exit(1)
            finally:
                run.close()
