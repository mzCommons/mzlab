"""Review synthetic library packages before any transfer, including at the active limit."""
# covers: mzlab/web/libreria-pick.js
from playwright.sync_api import sync_playwright, expect
from lib import ROOT

WEB = ROOT / "mzlab/web"


def check(browser, width):
    page = browser.new_page(viewport={"width": width, "height": 640})
    page.set_content('<main></main>')
    page.evaluate(r"""() => {
      window.I18N = {
        add: (_, strings) => window.labels = strings,
        t: (key, args) => labels[key].replace(/\{(\w+)\}/g, (_, k) => args[k])
      };
    }""")
    page.add_script_tag(path=WEB / "lang/en/libraries.js")
    page.evaluate("""async src => {
      const {coverage} = await import(URL.createObjectURL(new Blob([src], {type:"text/javascript"})));
      const pkg = (id, polarity, profile="expanded") => ({id, name:id, source:"<img> " + "a".repeat(80),
        polarity, profile, kind:"experimental", spectra:7, full:{size:20}, size:9, transport:{format:"mzlt/1",size:5}});
      const libraries = [pkg("positive",1),pkg("update",1,"best"),pkg("negative",-1),pkg("mzlab-mona",0),
        pkg("own",1,"single"),pkg("present",1,"same"),pkg("excluded",1,"pseudo")];
      const avail = {cat:{libraries},avail:[{id:"own",stato:"local"},{id:"present",stato:"installed"},{id:"update",stato:"update"}]};
      window.calls = [];
      window.render = count => coverage(document.querySelector("main"), {
        avail, count, download: ids => calls.push(ids), mb:String, busy:() => window.busy
      });
      render(15);
    }""", (WEB / "libreria-pick.js").read_text())
    go = page.get_by_role("button")
    summary = page.locator("summary")
    summary.press("Enter")
    expect(page.locator("li")).to_have_count(6)
    expect(page.locator("ul")).to_contain_text("mzlab-mona · <img>")
    expect(page.locator("ul")).not_to_contain_text("excluded")
    expect(page.locator("img")).to_have_count(0)
    expect(go).to_be_disabled()
    expect(page.locator("main")).to_contain_text("exceeds 16")
    assert page.evaluate("document.documentElement.scrollWidth") <= width
    select = page.get_by_role("combobox")
    select.select_option("-1")
    expect(page.locator("li")).to_contain_text("ESI−")
    select.select_option("1")
    expect(summary).to_contain_text("15 of 16 active · 1 new")
    expect(page.locator("ul")).to_be_visible()
    for label in ["Local file kept", "Downloaded", "Update available", "ESI+ · 5 MB download · 7 spectra · 20 MB on disk"]:
        expect(page.locator("ul")).to_contain_text(label)
    expect(page.locator("main")).to_contain_text("14 spectra · 40 MB on disk")
    expect(go).to_have_text("Download · 10 MB")
    page.evaluate("window.busy = true")
    go.click()
    assert page.evaluate("calls") == []
    page.evaluate("window.busy = false")
    go.click()
    expect(go).to_be_disabled()
    page.evaluate("render(16)")
    select.select_option("1")
    expect(go).to_be_disabled()
    page.evaluate("render(13)")
    go.click()
    assert page.evaluate("calls") == [["positive", "update"], ["positive", "update", "negative", "mzlab-mona"]]
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for width in (360, 1280):
            check(browser, width)
        browser.close()
