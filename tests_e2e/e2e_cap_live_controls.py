"""A browser capability notice must leave the last action reachable by pointer."""
# covers: mzlab/web/avviso-capacita.js
from e2e_flow_button_reports import serve_reports, sync_playwright, expect


def click_at_bottom(page, target):
    page.evaluate("window.scrollTo(0, document.documentElement.scrollHeight)")
    target.scroll_into_view_if_needed()
    assert target.evaluate("""el => {
      const b = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2));
    }"""), target.inner_text()
    target.click(timeout=3000)


def check(browser, width, height, touch):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=touch)
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], unexpected, "complete")
    page.goto("https://example.test/?flow=1")
    page.evaluate("""async () => {
      const header = document.createElement("header");
      document.body.prepend(header);
      header.append(document.querySelector("#nav"));
      window.cap = await import("/avviso-capacita.js");
      Object.assign(labels, {"cap.browser.close":"Close notice","cap.app":"Get the app",
                            "cap.missing":"Parallel indexing unavailable in this browser."});
      cap.segnala("indiceParallelo");
    }""")
    notice = page.locator("#cap-live")
    expect(notice).to_be_visible()
    for view in ("data", "draw"):
        page.evaluate("""name => {
          const section = document.createElement("section");
          section.id = "v-" + name;
          section.style.cssText = "padding:120vh 0 12px 16%;";
          const button = document.createElement("button");
          button.textContent = name;
          button.onclick = () => section.remove();
          section.append(button);
          document.body.append(section);
        }""", view)
        click_at_bottom(page, page.locator(f"#v-{view} button"))
    page.evaluate("""() => {
      E.files = [{file:"a"}]; document.dispatchEvent(new Event("filelist"));
      window.setView = view => {
        document.getElementById("v-flow").hidden = view !== "flow";
        document.dispatchEvent(new CustomEvent("tpview", {detail:{view}}));
      };
    }""")
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("tab", name="Export").click()
    dialog.get_by_text("Optional reports", exact=True).click()
    dialog.get_by_label("Batch quality").check()
    expect(notice).to_be_visible()
    click_at_bottom(page, dialog.get_by_role("button", name="Start", exact=True))
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    notice.get_by_role("button", name="Close notice").click()
    page.evaluate("cap.segnala('indiceParallelo')")
    expect(notice).to_have_count(0)
    page.evaluate("cap.segnala('cartella')")
    expect(notice.locator("a")).to_have_count(1)
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for size in [(1280, 800, False), (1440, 900, False), (820, 1180, True), (1180, 820, True)]:
            check(browser, *size)
            print("OK", size)
        browser.close()
