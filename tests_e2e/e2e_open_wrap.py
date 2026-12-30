"""The empty screen keeps long rejected filenames and recovery actions inside the viewport."""
# covers: mzlab/web/app-cards.css, mzlab/web/shell.js
from lib import Run, free_port, sync_playwright
from playwright.sync_api import expect


def check(page, extension):
    name = "Synthetic" + "x" * 174 + extension
    page.locator("#drop").evaluate("""(drop, name) => {
        const dataTransfer = new DataTransfer();
        dataTransfer.items.add(new File(["this is not a data file"], name));
        for (const type of ["dragenter", "dragover", "drop"])
            drop.dispatchEvent(new DragEvent(type, {dataTransfer, bubbles: true, cancelable: true}));
    }""", name)
    notice = page.locator("#unopen")
    expect(notice).to_contain_text(name, timeout=30000)
    action = notice.get_by_role("button", name="Details" if extension == ".mzML" else "How to convert")
    close = notice.locator("[data-a=close]")
    for width, height in ((820, 1180), (1180, 820), (1280, 800), (1440, 900)):
        page.set_viewport_size({"width": width, "height": height})
        expect(action).to_be_in_viewport(ratio=1)
        expect(close).to_be_in_viewport(ratio=1)
        assert notice.evaluate("""el => [document.documentElement, el].every(
            box => box.scrollWidth <= box.clientWidth)"""), (width, name)
    close.press("Enter")
    expect(notice).to_be_hidden()


with sync_playwright() as pw:
    for theme in ("light", "dark"):
        run = Run(port=free_port(), wd="/tmp/wd_unopen_wrap")
        try:
            page = run.page(pw, touch=True, color_scheme=theme, viewport={"width": 820, "height": 1180})
            page.wait_for_function("typeof upload === 'function' && !!document.querySelector('#drop').onclick")
            check(page, ".mzML")
            check(page, ".dummy")
            print("  ", ("long rejected filenames wrap in " + theme, "ok"))
        finally:
            run.close()
