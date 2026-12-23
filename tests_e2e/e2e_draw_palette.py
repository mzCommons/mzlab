"""Exercise the four Draw palette menus in an editor frame."""
# covers: mzlab/web/disegno-tavolozza.js, mzlab/web/lang/en/draw-palette.js
from pathlib import Path
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def main():
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path="/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None)
        page = browser.new_page()
        page.set_content('<button id="cut-line"></button><button id="cut-add"></button>'
                         '<button id="ds-apply"></button><button id="mech-arrow"></button>'
                         '<input type="radio" name="mech-kind" value="single">'
                         '<iframe width="460" height="540"></iframe>')
        for name in ("i18n", "lang/en/draw", "lang/en/draw-palette"):
            page.add_script_tag(path=WEB / (name + ".js"))
        frame = page.frames[1]
        frame.set_content('<style>nav{display:flex;flex-direction:column}button{width:44px;height:44px}'
                          '[role=menu] button{width:220px;display:flex}svg{width:18px;height:18px}</style>'
                          '<nav><button data-tp="bond-cuts"></button></nav>')
        page.evaluate("""async src => {
          const url = URL.createObjectURL(new Blob([src],{type:'text/javascript'}));
          const {mountPalette} = await import(url);
          URL.revokeObjectURL(url);
          window.calls = [];
          document.addEventListener('click', e => calls.push(e.target.id));
          const bar = document.querySelector('iframe').contentDocument.querySelector('nav');
          window.removeBar = mountPalette(bar, document, () => calls.push('arrows'));
        }""", (WEB / "disegno-tavolozza.js").read_text(encoding="utf-8"))
        buttons = frame.locator(".tpb-g > button")
        assert buttons.count() == 4
        cut = buttons.first
        cut.press("Alt+ArrowDown")
        frame.locator(":focus").press("ArrowDown")
        frame.locator(":focus").press("Enter")
        cut.press("Enter")
        assert page.evaluate("calls") == ["cut-add", "cut-add"]
        cut.click(position={"x": 40, "y": 40})
        frame.get_by_role("menuitem", name="Apply cut").click(timeout=2500)
        cut.press("Enter")
        assert page.evaluate("calls.slice(-2)") == ["ds-apply", "cut-add"]
        frame.locator("nav").evaluate("n=>n.style.flexDirection='row'")
        for i in range(4):
            buttons.nth(i).press("ArrowDown")
            menu = frame.get_by_role("menu")
            assert menu.count() == 1
            assert menu.evaluate("m => m.getBoundingClientRect().right <= innerWidth")
            frame.locator(":focus").press("Escape")
            assert buttons.nth(i).evaluate("b=>b===document.activeElement")
        buttons.nth(1).click(delay=550)
        frame.get_by_role("menuitem", name="Fishhook arrow").click(timeout=2500)
        assert page.locator("input").is_checked()
        assert page.evaluate("calls.at(-1)") == "mech-arrow"
        page.evaluate("removeBar()")
        assert not buttons.count() and frame.locator("[data-tp]").is_visible()
        browser.close()


if __name__ == "__main__":
    main()
