"""The example story (chapter 5 of the tour): every step by name with its try-it, the files loaded once, left and resumed, back across the two resolutions,
the keyboard, the choice at the end, and a session with a file of the student's own left as it is."""
# covers: mzlab/web/tour-story.js, mzlab/web/tour.js, mzlab/web/tour-dopo.js, mzlab/web/shell.js, mzlab/web/help-about.js, mzlab/web/index.html
import os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

r = Run(port=8923, wd="/tmp/wd123")
steps = []
FULL = ["FullScan-%dmin" % t for t in (0, 5, 10, 15, 30)]
# title of the step, files shown (None = the step does not choose them)
STORY = [
    ("One irradiation, four measurements", FULL),
    ("The parent falls", FULL),
    ("Products rise, then fall", FULL),
    ("What are they? Ask the fragments", ["MS2-15min"]),
    ("How much is left? Follow one transition", 9),
    ("Measure the peaks", 9),
    ("From areas to concentrations", 9),
    ("High resolution: a second compound", ["HRMS-0min"]),
    ("Its fragments, in the same run", ["HRMS-0min"]),
    ("Before and after", ["HRMS-0min", "HRMS-10min"]),
    ("Now with your files", None),
]
SHOWN = "[...new Set(E.files.filter(f => f.vis && !f.gone).map(f => f.file.split('#')[0].replace('.mzML', '')))]"

TRIO = "(([c, s, m, ...more]) => !more.length && c.type === 'chrom' && s.link === c.id && s.duo === m.id && m.dda === s.id)(E.panels)"


def at(pg, i, timeout=45000):
    """Waits for step i (from 0), checks its place, its files and its target."""
    title, files = STORY[i]
    pg.wait_for_function("() => { const d = document.querySelector('#tour-dialog'); return !!d && d.getAttribute('aria-busy') !== 'true' && d.querySelector('h3').innerText === %r; }" % title, timeout=timeout)
    assert f"Step {i + 1} of {len(STORY)}" in pg.inner_text("#tour-dialog .tour-hd"), (i, pg.inner_text("#tour-dialog .tour-hd"))
    text = pg.inner_text("#tour-dialog")
    assert not re.search(r"\d", text.split("\n", 1)[1]), f"no value of the data in the text: {text}"
    if files is not None:
        got = pg.evaluate(SHOWN)
        assert (len(got) == files if isinstance(files, int) else got == files), (title, got)
    assert title in pg.inner_text("#tour-live"), "the step is announced"
    assert pg.evaluate("document.querySelector('#tour-dialog').contains(document.activeElement)"), "the focus is in the bubble"
    pg.wait_for_function("""() => { const s = document.querySelector('#tour-spotlight').getBoundingClientRect(), d = document.querySelector('#tour-dialog').getBoundingClientRect();
        return s.width > 12 && s.height > 12 && d.left >= 0 && d.top >= 0 && d.right <= innerWidth && d.bottom <= innerHeight; }""", timeout=5000)
    # the shade is a disc around a small target: shorter than the diagonal, it left the far corner of the page bright
    assert pg.evaluate("parseFloat(getComputedStyle(document.querySelector('#tour-spotlight')).boxShadow.match(/([\\d.]+)px$/)[1]) >= Math.hypot(innerWidth, innerHeight)"), "the shade does not reach the corners"


def next_step(pg):
    try:
        pg.click("#tour-btn-next")
    except Exception:
        # Capture geometry before Playwright closes the page on failure.
        try:
            print("Tour Next failure", pg.evaluate("""() => {
                const box = el => el?.getBoundingClientRect().toJSON();
                return {step: TOUR.step, viewport: [innerWidth, innerHeight],
                    target: box(TOURSTORY.steps[TOUR.step]?.target()),
                    bubble: box(document.querySelector('#tour-dialog')),
                    next: box(document.querySelector('#tour-btn-next'))};
            }"""), flush=True)
        except Exception as diagnostic:
            print("Tour geometry unavailable", diagnostic, flush=True)
        raise


def start(pg):
    pg.click("#demobtn")
    pg.click("#demostory")


try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url.rsplit("/", 1)[1]) if "/esempi/" in q.url and ".mzML" in q.url else None)
        start(pg)
        at(pg, 0)
        assert pg.is_disabled("#tour-btn-back") and not pg.query_selector("#tour-invito")
        if axe_path():
            pg.add_script_tag(path=axe_path())
            bad = pg.evaluate("async () => (await axe.run('#tour-dialog')).violations.filter(v => ['serious', 'critical'].includes(v.impact)).map(v => v.id)")
            assert not bad, bad
        pg.keyboard.press("ArrowRight")
        at(pg, 1)
        pg.keyboard.press("ArrowRight")
        at(pg, 2)
        lit = "(() => { const a = document.querySelector('#tour-spotlight').getBoundingClientRect(), b = TOURSTORY.steps[2].target()?.getBoundingClientRect(); return !!b && Math.abs(a.x + 6 - b.x) < 2 && Math.abs(a.y + 6 - b.y) < 2 && Math.abs(a.width - 12 - b.width) < 2; })()"
        pg.wait_for_function(lit)
        # panels that arrive after the step is shown push its target away: the page goes to it again, and «Next» stays in the window
        pg.evaluate("document.querySelector('#dpanels').style.marginTop = '4000px'")
        inside = "(() => { const h = innerHeight, i = e => { const b = e.getBoundingClientRect(); return b.bottom > 0 && b.top < h; }; return i(TOURSTORY.steps[2].target()) && i(document.querySelector('#tour-btn-next')); })()"
        pg.wait_for_function(inside, timeout=10000)
        pg.evaluate("document.querySelector('#dpanels').style.marginTop = ''")
        pg.click("#tour-btn-back")
        at(pg, 1)
        next_step(pg)
        at(pg, 2)
        pg.wait_for_function(lit)
        steps.append(("a target pushed out of the window comes back with its step", "ok"))
        # the panel of the step is built again while the step is shown: the light goes to the new one, not to the corner of the page
        pg.evaluate("window.__old = TOURSTORY.steps[2].target().closest('.pnl'); closePanelWithUndo(E.panels.find(q => q.el === window.__old)); dispatchEvent(new Event('resize')); HISTORY.undo()")
        pg.wait_for_function("!window.__old.isConnected && " + lit, timeout=10000)
        steps.append(("the story starts from the examples and moves with the keyboard", "ok"))

        # the steps to try go on by themselves when the thing is done
        b = pg.locator(".pnl.chrom canvas").first.bounding_box()
        pg.mouse.click(b["x"] + b["width"] * 0.35, b["y"] + b["height"] * 0.5)
        at(pg, 3)
        next_step(pg)
        at(pg, 4)
        next_step(pg)
        at(pg, 5)
        pg.click("#pbar .iall")
        pg.click("[role=menuitem] >> text=Integrate every peak shown")
        at(pg, 6)
        pg.click("[data-qcal]")
        pg.wait_for_selector("#qcal-h", timeout=15000)
        assert pg.is_visible("#tour-dialog")
        pg.click("[data-qcal-close]")
        at(pg, 7)
        assert pg.evaluate("BANCO.on()"), "high resolution"
        steps.append(("the steps to try go on when the thing is done", "ok"))

        # left here: the files can stay, and Info goes on from the same step
        pg.keyboard.press("Escape")
        pg.wait_for_selector("#tour-scelta", timeout=5000)
        assert "example files" in pg.inner_text("#tour-scelta-txt")
        pg.click("#tour-sc-resta")
        assert not pg.query_selector("#tour-dialog") and not pg.query_selector("#tour-live")
        pg.click("button.hq[data-help=header]")
        assert pg.inner_text("#uip-tour").strip() == "Resume the story"
        pg.click("#uip-tour")
        at(pg, 7)
        steps.append(("left and resumed at the same step", "ok"))

        # back to the low-resolution files and forth again: nothing is downloaded twice
        pg.click("#tour-btn-back")
        at(pg, 6)
        assert not pg.evaluate("BANCO.on()")
        next_step(pg)
        for i in (7, 8, 9, 10):
            at(pg, i)
            if i == 8:      # one panel of each kind, tied: neither those of the low-resolution files nor a loose spectrum in place of the MS2
                assert pg.evaluate(TRIO), pg.evaluate("E.panels.map(p => [p.id, p.type, p.link, p.dda])")
            if i < 10:
                next_step(pg)
        assert len(asked) == len(set(asked)) == 18, sorted(asked)
        steps.append(("back across the two resolutions, each file downloaded once", "ok"))

        pg.click("#tour-btn-fine")
        pg.click("#tour-sc-via")
        pg.wait_for_function("() => !document.querySelector('#tour-scelta') && !E.files.some(f => !f.gone) && !ST.files.length", timeout=20000)
        assert not pg.evaluate("TOURSTORY.at")
        steps.append(("the end takes every example file away", "ok"))

        # a file of the student's own: the story does not start and the file stays on screen
        stage(pg, [str(ROOT / "mzlab" / "web" / "esempi" / "GC-EI.mzML")])
        pg.click("text=Load data")
        ready(pg)
        was = pg.evaluate(SHOWN)
        assert was and not pg.query_selector("#tour-dialog")
        pg.evaluate("TOUR.story()")
        pg.wait_for_selector("text=The story needs a session without other files", timeout=5000)
        assert not pg.evaluate("TOUR.active") and pg.evaluate(SHOWN) == was and len(asked) == 18
        steps.append(("a file of the student's own is left as it is", "ok"))
    r.close()
except Exception as e:
    import traceback
    steps.append(("run", f"FAIL line {traceback.extract_tb(e.__traceback__)[0].lineno}: {type(e).__name__} {e}"))
    r.close()

for s in steps:
    print(" ", s)
r.report()
