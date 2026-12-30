"""The drawing of a Flow run that goes on (flow/lazy/flow-button-signals.js), as e2e_flow_button.py checks it."""
import re
from pathlib import Path

from playwright.sync_api import expect


def check_drawing(pg, page):
    """The drawing of the run: the signals of the files already read, with the numbers of the one under the pointer."""
    canvas, words = page.get_by_role("img", name=re.compile("peaks in")), page.locator(".flow-signals output")
    expect(canvas).to_have_accessible_name("1,200 peaks in 1 of 2 files")
    expect(words).to_be_hidden()
    box = canvas.bounding_box()
    # the last signal is at the right end of the line of its file, the first of two rows
    zoom = box["width"] / canvas.evaluate("c => c.clientWidth")
    end = {"x": box["width"] - 14 * zoom, "y": (box["height"] - 13 * 2.9 * zoom) / 2 - 3 * zoom}
    canvas.hover(position=end)
    expect(words).to_have_text(re.compile(r"222\.2222, 3\.00 min, a\.mzML"))
    pg.mouse.move(0, 0)
    expect(words).to_be_hidden()
    pg.evaluate("window.both = true; window.event({group:'one',passo:'det',stato:'running',parte:2,di:2})")
    expect(canvas).to_have_accessible_name("2,400 peaks in 2 of 2 files")
    pg.evaluate("window.both = false")


def tab(modal, name):
    return modal.get_by_role("tab", name=re.compile("^" + name))


def check_step_keys(pg, modal, width):
    expect(modal.get_by_role("tab")).to_have_count(5)
    expect(tab(modal, "Files")).to_contain_text("1 file")
    tab(modal, "Files").focus()
    vertical = width <= 700
    expect(modal.get_by_role("tablist")).to_have_attribute("aria-orientation", "vertical" if vertical else "horizontal")
    if vertical:
        pg.keyboard.press("ArrowRight")
        expect(tab(modal, "Files")).to_be_focused()
    pg.keyboard.press("ArrowDown" if vertical else "ArrowRight")
    expect(tab(modal, "Find peaks")).to_be_focused()
    expect(modal.get_by_role("tabpanel")).to_have_count(1)
    expect(modal.get_by_role("tabpanel")).to_have_accessible_name(re.compile("Find peaks"))
    pg.keyboard.press("End")
    expect(tab(modal, "Export")).to_have_attribute("aria-selected", "true")
    pg.keyboard.press("Home")
    expect(tab(modal, "Files")).to_be_focused()
    boxes = modal.get_by_role("tab").evaluate_all("all => all.map(b => b.getBoundingClientRect().top)")
    assert len(set(boxes)) == (1 if width > 700 else 5), boxes


def check_stages(pg, page, running):
    """The guided batch draws intermediate tables without advancing the meter."""
    pg.evaluate("""async () => {
      const {F} = await QTOOLS.flowBoot();
      const [data] = await F.batch.signals("one", ["a.mzML"]);
      const parent = new TextEncoder().encode(JSON.stringify({parent:{mz:data.mz[0]}}));
      const interp = new Uint8Array([...parent, ...new TextEncoder().encode("{}")]);
      const original = window.PIPEV;
      window.restoreReader = () => { window.PIPEV = original; };
      window.PIPEV = {readFeat: () => ({...data, rows:2, files:1, meta:{inputs:[{name:data.file}]},
        id:[1,2], interp_id:[1,2], interp_off:[0,parent.length,interp.length], interp})};
      window.sendStage = stage => window.stage({group:"one", stage, read:async () => interp});
      sendStage("groups");
    }""")
    drawing = page.locator(".flow-signals canvas")
    expect(drawing).to_have_accessible_name("2 rows matched across files")
    pg.evaluate("sendStage('products')")
    expect(drawing).to_have_accessible_name("1 of 1 possible products")
    pg.evaluate("restoreReader()")
    expect(running.locator("output")).to_have_text("20 %")


def check_closed_stage(pg):
    assert not pg.evaluate("""() => {
      let read = false;
      window.stage({group:"one", stage:"products", read:async () => { read = true; return null; }});
      return read;
    }"""), "A finished run must ignore late product stages"


def check_progress_text(running):
    assert running.evaluate("""bar => {
        const text = bar.querySelector("p"), step = text.querySelector("strong");
        const original = step.textContent;
        try {
            step.textContent = "SampleGroup".repeat(6) + ": " + original;
            return text.scrollWidth <= text.clientWidth + 1 &&
                text.getBoundingClientRect().right <= bar.querySelector("button").getBoundingClientRect().left;
        } finally {
            step.textContent = original;
        }
    }"""), "long group names must wrap before Cancel"


def check_group_names(pg):
    """The bar names the group at work by what tells it from the others; one group has no name."""
    pg.add_script_tag(path=Path(__file__).resolve().parent.parent / "mzlab/web/lang/en/flow-setup.js")
    got = pg.evaluate("""() => {
        const plan = (id, preset, polarity) => ({ id, preset, plan: { steps: [{ id: "f", step: "features.detect@1", params: polarity ? { polarity } : {} }, { id: "link", step: "tp.link@1" }] } });
        const F = { nameOf: () => ["Align samples"] };
        return [[plan("g1", "hrms", 1)], [plan("g1", "hrms", 1), plan("g2", "hrms", -1)], [plan("g1", "hrms", 1), plan("g2", "dia", 1)], [plan("g1", "hrms", 1), plan("g2", "hrms", 1)], [plan("g1"), plan("g2")]].map(plans => {
            const host = document.createElement("div"); document.body.append(host);
            const wait = QTOOLS.guided.wait.show({ host, visible: () => true }, F, { request: { files: [] }, plans }, () => {});
            wait.event({ group: "g1", passo: "link", stato: "running", frac: .25 });
            const said = host.querySelector("#flow-running p strong").textContent;
            wait.end(host, ""); host.remove(); document.getElementById("flow-running")?.remove();
            return said;
        });
    }""")
    hrms = pg.evaluate("I18N.t('flow.start.hrms.ms1.dda')")
    assert got == ["Align samples", "Positive: Align samples", f"{hrms}, positive: Align samples", f"Group 1, {hrms}, positive: Align samples", "Group 1: Align samples"], got


def check_activity(pg):
    """A silent worker never earns progress. Exercise the same bar in both shells."""
    pg.evaluate("""() => {
        const host = document.createElement("div");
        document.body.append(host);
        const guide = {host, visible: () => true};
        const choice = {request:{files:[]}, plans:[{id:"one",plan:{steps:[{id:"link",step:"tp.link@1"}]}}]};
        const F = {nameOf: () => ["Link product spectra"]};
        window.beginLink = () => {
            window.link = QTOOLS.guided.wait.show(guide, F, choice, () => window.cancelledLink = true);
            link.event({group:"one", passo:"link", stato:"running", frac:.25});
        };
        window.endLink = () => link.end(host, "Finished");
        beginLink();
    }""")
    bar = pg.locator("#flow-running")
    expect(bar).to_have_attribute("data-activity", "live")
    expect(bar.locator("output")).to_have_text("25 %")
    moves = "e=>getComputedStyle(e,'::after').animationName"
    assert bar.evaluate(moves) == "flow-glint"      # it moves with no report at all, and the number stays
    pg.evaluate("document.documentElement.setAttribute('data-a11y-reduce','')")
    assert bar.evaluate(moves) == "none"
    pg.evaluate("document.documentElement.removeAttribute('data-a11y-reduce')")
    pg.emulate_media(reduced_motion="reduce")
    assert bar.evaluate(moves) == "none"
    pg.evaluate("performance.now = () => Performance.prototype.now.call(performance) + 61000")
    expect(bar.locator(".flow-clock")).to_have_text(re.compile(r"^\s*1:\d\d elapsed$"))      # a step without a count: only the time
    expect(bar).to_have_attribute("data-activity", "live")
    pg.evaluate("performance.now = () => Performance.prototype.now.call(performance) + 200000")
    expect(bar).to_have_attribute("data-activity", "stale")
    expect(bar).to_contain_text("This step is slow: no progress for 3:")
    expect(bar.locator("output")).to_have_text("25 %")
    assert bar.evaluate("e=>e.scrollWidth <= e.clientWidth")
    pg.evaluate("link.event({group:'one',passo:'link',stato:'running',frac:.3})")
    expect(bar).to_have_attribute("data-activity", "live")
    expect(bar.locator("output")).to_have_text("30 %")
    bar.get_by_role("button", name="Cancel").press("Enter")
    assert pg.evaluate("window.cancelledLink")
    expect(bar.locator(".flow-clock")).to_be_empty()
    pg.evaluate("endLink()")
    for state in ("done", "error", "cancelled", "refused"):
        pg.evaluate("state=>{beginLink(); link.event({group:'one',passo:'link',stato:state})}", state)
        expect(bar.locator(".flow-clock")).to_be_empty()
        if state != "done":
            expect(bar.locator("output")).to_have_text("25 %")
            expect(bar).to_contain_text("Flow cancelled." if state == "cancelled" else "Flow could not finish.")
        assert not bar.evaluate("e=>e.hasAttribute('data-activity')")
        pg.evaluate("endLink()")
        expect(bar).to_have_count(0)
    pg.evaluate("delete performance.now")
    check_group_names(pg)


PARENT_DRAW = """
export async function ask(request, kind) {
  const {spec} = JSON.parse(request);
  if (kind !== "draw") throw Error(kind);
  (window.drawn ||= []).push(spec);
  if (window.holdDrawing) await new Promise(resolve => window.finishDrawing = resolve);
  if (window.drawError) throw Error("offline");
  return JSON.stringify({svg:'<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><path d="M0 0L20 20"/></svg>'});
}"""


def check_parent_preview(pg, modal, field, said):
    """One drawing for both groups. A late draw cannot replace an edited parent."""
    preview = modal.get_by_role("img", name="Parent structure")
    typed = "C[C@H](O)C(=O)O"
    field.fill(typed)
    field.press("Tab")
    expect(preview).to_be_visible()
    expect(preview).to_have_count(1)
    expect(said).to_contain_text("[M-H]-")
    assert pg.evaluate("window.asked.tp.query") == typed
    assert pg.evaluate("window.drawn.at(-1)") == "C[CH](O)C(=O)O"
    pg.evaluate("""window.pickMolecule({id:"st", name:"Synthetic", formula:"C4H8", smiles:"C/C=C/C"})""")
    pg.wait_for_function("window.drawn.at(-1) === 'C-C=C-C'")
    assert pg.evaluate("window.asked.tp.candidates[0].smiles") == "C/C=C/C"
    field.fill(typed)
    field.press("Tab")
    expect(preview).to_be_visible()
    field.fill("C3H6O3")
    expect(preview).to_have_count(0)
    field.press("Tab")
    expect(said).to_contain_text("Rules that need a structure are not used")
    expect(preview).to_have_count(0)
    pg.evaluate("window.holdDrawing = true")
    field.fill(typed)
    field.press("Tab")
    pg.wait_for_function("!!window.finishDrawing")
    field.fill("Twin")
    pg.evaluate("window.holdDrawing = false; window.finishDrawing()")
    field.press("Tab")
    expect(said.get_by_role("button").first).to_be_visible()
    expect(preview).to_have_count(0)
    pg.evaluate("window.drawError = true")
    field.fill(typed)
    field.press("Tab")
    expect(modal.get_by_text("Parent structure preview unavailable.")).to_be_visible()
    pg.evaluate("window.drawError = false")
    return preview
