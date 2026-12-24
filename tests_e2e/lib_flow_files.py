"""The files the Flow page takes from the list of Data, as e2e_flow_button.py checks them."""
from playwright.sync_api import expect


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


def check_files(pg, modal, none, trigger):
    """The files open in Data are the ones on the page, also when they change while it is open; a closed list leaves some of them out."""
    boxes, files = modal.locator(".flow-files label:not(.flow-kind) input"), modal.locator(".flow-files > summary")
    expect(boxes).to_have_count(1)
    assert pg.evaluate("window.taken") == [["a"]]
    pg.evaluate("""() => {
      window.ST = {files:[{name:"a",use:true},{name:"b",use:true},{name:"c",use:false}]};
      E.files.push({file:"c",vis:true});
      document.dispatchEvent(new Event("filelist"));
    }""")
    expect(boxes).to_have_count(2)
    expect(modal).to_contain_text("full scan")
    expect(none).to_be_hidden()
    expect(trigger).to_be_focused()  # the page fills in without taking the focus from the menu
    expect(files).to_have_text("All 2 open files")
    expect(boxes.first).to_be_hidden()
    files.click()
    kind = modal.get_by_label("Full scan, high resolution, positive")
    boxes.first.uncheck()
    expect(files).to_have_text("1 of 2 open files")
    assert kind.evaluate("c => c.indeterminate")
    kind.check()
    expect(files).to_have_text("All 2 open files")
    return boxes, files
