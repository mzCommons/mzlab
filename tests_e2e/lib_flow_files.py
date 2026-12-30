"""The files the Flow page takes from the list of Data, as e2e_flow_button.py checks them."""
from playwright.sync_api import expect
from lib import BROWSER

# WebKit on macOS moves Tab only between form fields; Alt+Tab visits every control, like Tab elsewhere
TAB_KEY = "Alt+Tab" if BROWSER == "webkit" else "Tab"


def check_slow_download(pg, modal):
    """The files chosen in Data while the first download runs are the ones that Flow takes."""
    held = []
    pg.route("**/flow-button-result.js", lambda route: held.append(route))
    with pg.expect_request("**/flow-button-result.js"):
        pg.evaluate("""() => { E.files=[{file:"old"}]; document.dispatchEvent(new Event("filelist")); setView("data");
          E.files=[{file:"a"},{file:"a#2"},{file:"b",vis:false}]; document.dispatchEvent(new Event("filelist")); setView("flow"); }""")
    expect(modal).to_have_count(0)
    held[0].fallback()
    expect(modal.locator(".flow-files > summary")).to_have_text("The open file")
    assert pg.evaluate("window.taken") == [["a"]], pg.evaluate("window.taken")


def check_files(pg, modal, none):
    """The files open in Data are the ones on the page, also when they change while it is open; a closed list leaves some of them out."""
    boxes, files = modal.locator(".flow-files label:not(.flow-kind) input"), modal.locator(".flow-files > summary")
    expect(boxes).to_have_count(1)
    assert pg.evaluate("window.taken") == [["a"]]
    # whatever it is: Safari on a Mac does not give the focus to the button the mouse clicked
    held = pg.evaluate_handle("document.activeElement")
    pg.evaluate("""() => {
      window.ST = {files:[{name:"a",use:true},{name:"b",use:true},{name:"c",use:false}]};
      E.files.push({file:"c",vis:true});
      document.dispatchEvent(new Event("filelist"));
    }""")
    expect(boxes).to_have_count(2)
    expect(modal).to_contain_text("full scan")
    expect(none).to_be_hidden()
    assert pg.evaluate("e => e === document.activeElement", held)  # the page fills in without taking the focus
    expect(files).to_have_text("All 2 open files")
    expect(boxes.first).to_be_visible()
    kind = modal.get_by_label("Full scan, high resolution, positive")
    boxes.first.uncheck()
    expect(files).to_have_text("1 of 2 open files")
    assert kind.evaluate("c => c.indeterminate")
    kind.check()
    expect(files).to_have_text("All 2 open files")
    return boxes, files


def check_cancelled_reading(pg, modal, boxes):
    """Files leave the run while the page is still reading them: the page says it is reading and starts again from the new list, it never stays blank."""
    pg.evaluate("""() => { window.real = F.batch.fromData; window.held = 0;
      F.batch.fromData = () => (window.held++, new Promise(() => {}));      // a reading that never ends
      window.pickB = use => { ST.files[1].use = use; document.dispatchEvent(new Event("change")); };
      pickB(false); }""")
    reading = modal.get_by_text("Reading the selected files")
    expect(reading).to_be_visible()
    pg.wait_for_function("() => window.held === 1")
    pg.evaluate("pickB(true)")
    pg.wait_for_function("() => window.held === 2")
    expect(reading).to_be_visible()
    pg.evaluate("F.batch.fromData = window.real; pickB(false)")
    expect(boxes).to_have_count(1)
    pg.evaluate("pickB(true)")
    expect(boxes).to_have_count(2)


def check_ends(pg, modal, start, study):
    """Results that end in another way: the products of a molecule, a stopped run, two groups with one preset. `study` fills the settings."""
    # The molecule is the first row of its products, wherever the table has it.
    modal.get_by_role("button", name="New run").click()
    pg.evaluate("window.last = 'parent'; window.outcome = {}")
    study(modal)
    start.click()
    expect(modal.get_by_text("TP (2)", exact=True)).to_have_attribute("aria-pressed", "true")
    expect(modal.locator("tbody tr").first).to_contain_text("Signal 100")
    pg.evaluate("window.last = ''")
    # A run the user stopped says so, also with one group.
    modal.get_by_role("button", name="New run").click()
    pg.evaluate("""() => {
      window.outcome = {state: 'stopped', files: []};
      window.requests = [];
      window.originalStart = F.batch.start;
      F.batch.start = async (q, o) => {
        requests.push(JSON.stringify(q));
        const result = await originalStart(q, o);
        // Only the middle run stays on the Flow page.
        if (requests.length !== 2) await new Promise(resolve => window.finish = resolve);
        return result;
      };
    }""")
    study(modal)
    start.click()

    def finish_in_data(status):
        running = pg.locator("#flow-running")
        expect(running).to_contain_text("features.detect")
        pg.evaluate("setView('data'); window.finish()")
        expect(running.get_by_role("status")).to_have_text(status)
        running.get_by_role("button", name="Show the results").click()
        expect(pg.locator("#flow-review-title")).to_be_focused()

    finish_in_data("Flow cancelled.")
    expect(modal.get_by_role("heading", name="stopped")).to_be_visible()
    retry = modal.get_by_role("button", name="Retry with the same settings")
    expect(retry).to_be_visible()
    assert pg.evaluate("requests.length") == 1
    pg.evaluate("window.outcome.files = [{file:'b', state:'error', step:'det', error_key:'err.demo'}]")
    retry.press("Enter")
    expect(modal.locator(".flow-omitted")).to_have_count(1)
    expect(retry).to_have_count(1)
    pg.evaluate("window.outcome = {}")
    retry.press("Enter")
    finish_in_data("Flow has finished.")
    expect(modal.get_by_text("All (101)", exact=True)).to_be_visible()
    expect(retry).to_have_count(0)
    assert pg.evaluate("requests.length === 3 && requests.every(q => q === requests[0])")
    pg.evaluate("() => { F.batch.start = originalStart; }")
    # Two groups with one preset have their polarity in the name; a group alone, or beside another preset, has not.
    names = pg.evaluate("""() => { const { words } = QTOOLS.guided, sign = {a: 1, b: -1, c: -1}, groups = Object.keys(sign).map(group => ({ group, preset: group === "c" ? "mrm" : "q1" }));
      words.signs({ groups }, groups.map(g => ({ id: g.group, plan: { steps: [{ step: "features.detect@1", params: { polarity: sign[g.group] } }] } }))); return groups.map(g => g.sign || ""); }""")
    assert names == ["positive", "negative", ""], names


# The app answers on a scheme of its own, which no browser of a test has. The call fails here as it does in Chromium,
# before the browser sees it: WebKit reports a refused scheme as an error of the page, even when the page catches it.
NO_APP = """const real = window.fetch.bind(window);
window.fetch = (url, options) => String(url).startsWith("mzlab:") ? Promise.reject(new TypeError("no app")) : real(url, options);"""


def show_more_by_keyboard(pg, modal):
    """Reach Show more with Tab and press it: a focus given by script after a mouse click is not :focus-visible in Firefox,
    and the page moves the focus to the new rows only for the keyboard."""
    more = modal.get_by_role("button", name="Show more", exact=True)
    modal.locator("tbody tr").last.locator("button").last.focus()
    for _ in range(5):
        pg.keyboard.press(TAB_KEY)
        if more.evaluate("b => b === document.activeElement"):
            break
    expect(more).to_be_focused()
    pg.keyboard.press("Enter")
