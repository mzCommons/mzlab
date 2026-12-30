"""Review one library candidate locally and export a snapshot without altering another match; the isolation chip of «What is it?» and its record."""
# covers: mzlab/web/libreria-review.js, mzlab/web/libreria-finestra.js, mzlab/web/libreria-isolamento.js, mzlab/web/libreria-misurato.js, mzlab/web/ident-controlli.js
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def exercise(pg):
    # A local, secure origin with no server or requests to library providers.
    pg.route("**/*", lambda route: route.fulfill(content_type="text/html", body="<main></main>"))
    pg.goto("http://localhost/")
    pg.evaluate("window.I18N = {add(_, m){this.labels=m}, t(k){return this.labels[k]}}")
    pg.add_script_tag(content=(WEB / "lang/en/library-review.js").read_text())
    pg.add_script_tag(type="module", content=(WEB / "libreria-review.js").read_text() + "\nwindow.bindReview = reviewButton;")
    pg.evaluate("window.LIVELLI = {thresholds: () => ({entropy: 0.75})}")
    pg.wait_for_function("!!window.bindReview")
    pg.evaluate("""() => {
      const view = {q:{peaks:[[100,2]], f:{file:"test.mzML"}, sid:3, no:7, rt:1.5, pol:1},
        st:{lv:{proposed:"2"}, decided:"3", prec:202, v:5, frag:0.01, sel:{k:"id"},
          iso:{isolationShare:0.55, isolationScans:3, isolationChimeric:3, isolationWindowAssumed:true}}, ctx:{}, d:{open:true}};
      const rs = ["A","B"].map(accession => ({accession, name:"Same name", lib:"Test", shared:3, ent:0.89, mz:[100], it:[1]}));
      view.st.res = {results: rs};
      for (const r of rs) bindReview(document.querySelector("main"), view, r);
    }""")
    buttons = pg.locator("[data-review=open]")
    buttons.first.click()
    pg.locator("dialog textarea").fill("=1+2\tline\nnext")
    pg.locator("dialog select").select_option("reviewed")
    pg.get_by_role("button", name="Save").click()
    buttons.last.click()
    assert pg.locator("dialog textarea").input_value() == ""
    pg.keyboard.press("Escape")
    buttons.first.click()
    assert pg.locator("dialog select").input_value() == "reviewed"
    for fmt in ("JSON", "TSV"):
        with pg.expect_download() as download:
            pg.get_by_role("button", name=fmt).click()
        text = download.value.path().read_text()
        if fmt == "JSON":
            data = json.loads(text)
            assert data["scan"] == 7 and data["accession"] == "A" and data["version"] is None
            assert data["shared"] == 3 and data["thresholds"] == {"entropy": 0.75} and data["proposedLevel"] == "2" and data["decidedLevel"] == "3" and data["rank"] == 1 and data["candidates"] == 2 and data["tiedWith"] == 1 and data["tiedIds"] == "B" and data["note"] == "=1+2\tline\nnext"
            assert data["isolationShare"] == 0.55 and data["isolationScans"] == 3 and data["isolationWindowAssumed"] is True
        else:
            assert len(text.splitlines()) == 2 and "'=1+2 line next" in text
    pg.locator("dialog textarea").fill("Revised")
    pg.get_by_role("button", name="Save").click()
    buttons.first.click()
    assert pg.locator("dialog textarea").input_value() == "Revised"


ROWS = {  # what the stubbed route answers, by precursor: the engine's row, or nothing
    "300.1": {"n_ms2": 3, "n_read": 3, "n_purity": 3, "purity": 0.55, "n_chimeric": 3, "window_assumed": True, "isotope_status": "no_formula", "isotope": []},
    "301.1": {"n_ms2": 3, "n_read": 3, "n_purity": 0, "purity": None, "n_chimeric": 0, "window_assumed": False, "isotope_status": "no_formula", "isotope": []},
    "302.1": {"n_ms2": 3, "n_read": 3, "n_purity": 3, "purity": 0.97, "n_chimeric": 0, "window_assumed": False, "isotope_status": "no_formula", "isotope": []},
    "304.1": {"n_ms2": 3, "n_read": 3, "n_purity": 3, "purity": 0.98, "n_chimeric": 0, "window_assumed": False, "isotope_status": "no_formula", "isotope": [],
              "isolated": {"scan": 12, "rt": 5.25, "isotope": 1, "monoisotopic": False, "better": {"scan": 16, "rt": 5.3}}},
}


def exercise_isolation(pg):
    """The chip says the share on the precursor, amber under 80 %, and «unknown» when the file does not tell; the record keeps unknown as null."""
    def serve(route):
        url = route.request.url
        if "/api/rawchecks" in url:
            prec = url.split("precursor=")[1].split("&")[0]
            if prec == "304.1":
                assert "&at=5.2500" in url, url
            if prec == "303.1":
                return route.fulfill(status=500, body="no")
            return route.fulfill(content_type="application/json", body=json.dumps({"op": "checks", "rows": [ROWS[prec]]}))
        name = url.split("localhost/")[-1].split("?")[0]
        if name.endswith(".js") and (WEB / name).is_file():
            return route.fulfill(content_type="text/javascript", body=(WEB / name).read_text())
        route.fulfill(content_type="text/html", body="<main></main>")
    pg.route("**/*", serve)
    pg.goto("http://localhost/")
    pg.evaluate(r"""window.I18N = {labels:{}, add(_, m){Object.assign(this.labels, m)},
      t(k, a){return (this.labels[k] ?? k).replace(/\{(\w+)\}/g, (_, n) => (a && a[n] != null ? a[n] : ""))}}""")
    for name in ("html-sicuro.js", "lang/en/libraries.js", "lang/en/bn.js"):
        pg.add_script_tag(content=(WEB / name).read_text())
    pg.add_script_tag(type="module", content='window.ISO = await import("/libreria-isolamento.js");')
    pg.wait_for_function("!!window.ISO")
    def show(prec):
        return pg.evaluate("""async prec => {
          document.body.innerHTML = '<div id="d"><span id="lw-iso"></span></div>';
          const d = document.getElementById("d"), st = {prec};
          window.ISO.mountIsolation({q: {f: {k: 0}, prec, rt: 5.25, isolation: prec === 304.1 ? {source: "file"} : null}, d, st, L: {profOf: () => ({hr: true})}});
          await new Promise(r => setTimeout(r, 300));
          const c = document.getElementById("lw-iso-chip");
          return {better: d.querySelector("[data-better]")?.textContent, text: c && c.textContent, cls: c && c.className, title: c && c.title, iso: st.iso};
        }""", prec)
    chimeric = show(300.1)
    assert chimeric["text"] == "Precursor share 55 % · possible co-isolation" and "warn" in chimeric["cls"], chimeric
    assert "was assumed, not read" in chimeric["title"] and chimeric["iso"]["isolationShare"] == 0.55 and chimeric["iso"]["isolationWindowAssumed"] is True, chimeric
    clean = show(302.1)
    assert clean["text"] == "Precursor share 97 %" and "warn" not in clean["cls"] and "was assumed, not read" not in clean["title"], clean
    assert clean["better"] is None, clean
    off = show(304.1)      # the window was on M+1: said before the share, with the scan of the same peak that isolated M
    assert off["text"] == "Window on M+1" and "leaves out M" in off["title"] and "Precursor share 98 %" in off["title"], off
    assert off["better"] == "Open scan of M, RT 5.30", off
    exercise_measured(pg)
    for prec in (301.1, 303.1):   # no MS1 evidence, and a failed request: unknown, never «pure»
        unknown = show(prec)
        assert unknown["text"] == "Isolation unknown" and "warn" not in unknown["cls"], unknown
        assert unknown["iso"] == {"isolationShare": None, "isolationScans": None, "isolationChimeric": None, "isolationWindowAssumed": None}, unknown


def exercise_measured(pg):
    """The scores before the isotope peaks were joined: said when they differ, with two more columns in a saved table."""
    got = pg.evaluate("""async () => {
      const m = await import("/libreria-misurato.js"), r = {ent: 0.9, cos: 0.95, measured: {ent: 0.61, cos: 0.66}}, same = {ent: 0.9, cos: 0.95, measured: {ent: 0.9, cos: 0.95}};
      const on = m.measuredColumns([same, r]), off = m.measuredColumns([same]);
      return {text: m.measuredText(r), none: m.measuredText(same), head: on.head, cells: [on.cells(r), on.cells({ent: 0.5, cos: 0.4})], off: [off.head, off.cells(same)]};
    }""")
    assert got["text"] == "Isotope peaks joined. As measured: entropy 0.610, cosine 0.660" and got["none"] == "", got
    assert got["head"] == ["Entropy as measured", "Cosine as measured"] and got["cells"] == [[0.61, 0.66], [0.5, 0.4]] and got["off"] == [[], []], got


if __name__ == "__main__":
    with sync_playwright() as driver:
        browser = driver.chromium.launch()
        try:
            exercise(browser.new_page())
            exercise_isolation(browser.new_page())
        finally:
            browser.close()
    print("OK local review, edit, separate accessions, JSON/TSV and the isolation chip")
