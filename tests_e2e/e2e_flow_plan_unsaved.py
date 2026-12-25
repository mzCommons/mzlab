"""A Flow plan changed by hand in Advanced is unsaved work: a reload asks first. Undo back to the first plan, «Save plan» and an opened plan end it; going back to the page does not."""
# covers: flow/lazy/flow-page.js, flow/lazy/flow-button-canvas.js, mzlab/web/dirty-registry.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
DIRTY = "import(new URL('dirty-registry.js', QTOOLS.ctx.base).href).then(m => m.dirtyIds().includes('flow'))"
r = Run(port=9305, wd="/tmp/wd_flow_plan_unsaved")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        asked = []
        pg.on("dialog", lambda d: (asked.append(d.type), d.dismiss()))
        def advanced():
            pg.locator("#flow-start").click(); pg.locator("#flow-advanced").click(); wait_for_js(pg, "!!(window.FLOW && FLOW.current && FLOW.current.refresh)", 60000); hold(pg, 300)
        def is_dirty(on):
            hold(pg, 200); assert pg.evaluate(DIRTY) is on, f"unsaved work: {not on}, plan of {pg.evaluate('FLOW.current.plan.steps.length')} steps"
        def add(): pg.evaluate("() => { const S = FLOW.current; FLOW.addStep(S.plan, S.reg, 'features.detect'); S.refresh(null); }")
        def reload_asks(on):
            asked.clear(); go = "() => { window.stays = true; setTimeout(() => location.reload(), 0); }"
            if on: pg.evaluate(go); hold(pg, 1000)
            else:
                with pg.expect_navigation(): pg.evaluate(go)
            assert (asked == ["beforeunload"]) is on, f"asked: {asked}"; assert bool(pg.evaluate("window.stays === true")) is on, "the page did not do what the answer says"
        advanced()
        step("a canvas only looked at has nothing to lose", lambda: is_dirty(False))
        count = lambda: pg.evaluate("FLOW.current.plan.steps.length")
        def edited():
            was = count(); add(); is_dirty(True); reload_asks(True); assert count() > was, "the step is gone"
        step("a step added by hand: the reload asks and the plan stays", edited)
        def undo(): pg.evaluate("FLOW.current.undo()"); is_dirty(False); pg.evaluate("FLOW.current.redo()"); is_dirty(True)
        step("Undo back to the first plan ends it, Redo starts it again", undo)
        def saved():
            with pg.expect_download() as d: pg.get_by_role("button", name="Save plan", exact=False).first.click()
            saved.file, saved.steps = d.value.path(), count(); is_dirty(False); add(); is_dirty(True)
        step("«Save plan» ends it, the next change starts it again", saved)
        def opened(): pg.set_input_files("#fl-file", {"name": "mine.json", "mimeType": "application/json", "buffer": open(saved.file, "rb").read()}); wait_for_js(pg, f"FLOW.current.plan.steps.length === {saved.steps}", 8000); is_dirty(False)
        step("a plan opened from a file is safe", opened)
        step("the reload does not ask any more", lambda: reload_asks(False))
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
