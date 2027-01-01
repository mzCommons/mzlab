"""Synthetic mixed-polarity scan, units and charge-aware MS² annotations (#10520)."""
# covers: mzlab/web/ms2-annotations.js
from pathlib import Path

from playwright.sync_api import sync_playwright, expect

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def run(page):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.route("https://example.test/ms2.js", lambda route: route.fulfill(
        path=str(WEB / "ms2-annotations.js"), content_type="text/javascript"))
    page.route("https://example.test/", lambda route: route.fulfill(
        body='<main><div class="ttl"></div><canvas tabindex="0"></canvas></main>', content_type="text/html"))
    page.goto("https://example.test/")
    page.evaluate("""async () => {
      const mod = await import("/ms2.js");
      const f = {k: 0, polarity: "mixed"};
      const d = {sid: 0, mz: [101.19999694824219], y: [11], scan: {sid: 0, extra: [{cv:"MS:1000516",values:[1]}]}};
      const a = {data: [{f,d}], dec: 1}, p = {_a: a, level: 2, el: document.querySelector("main"), cv: document.querySelector("canvas")};
      Object.assign(window, {
        E: {files: [f]}, I18N: {t: k => k, num: (v,n) => v.toFixed(n)}, h: String.raw, subText: String,
        defAdduct: ([file]) => file.polarity === "negative" ? "[M-H]-" : "[M+H]+",
        J: async url => { if (url !== "api/scaninfo?k=0&sid=0") throw Error(url); return {polarity: "negative"}; },
        TDATI: {table: t => { window.table = t; }},
        inspect: (unit, dec) => {
          const s = a.ms2;
          s.settings = {unit, adduct: "[M+Cl]-"};
          a.dec = dec;
          const c = {formula: "C2", charge: 1, err_ppm: 2.356, err_mda: 0.238};
          s.result = {precursor: {charge: 2, mz: 111}, counts: {assigned: 1}, ref: {mz: 111},
            peaks: [{status: "ok", i: 0, mz: d.mz[0], cands: [c]}]};
          const label = mod.prepare(p).get(d.mz[0]);
          s.result.peaks[0].cands.push({...c, charge: 2});
          mod.commands({p,a}, "spec.ms2Formulas")[1].run();
          return {label, ...window.table};
        }
      });
      mod.prepare(p);
    }""")
    button = page.locator("[data-ms2-setup]")
    button.click()
    expect(page.locator('[name="adduct"]')).to_have_value("[M-H]-")
    page.keyboard.press("Escape")
    expect(page.locator("dialog")).to_have_count(0)
    for unit, dec, mass, error in [("mda", 1, "101.2", "0.24"), ("ppm", 4, "101.2000", "2.4")]:
        table = page.evaluate("args => inspect(...args)", [unit, dec])
        assert table["label"] == "C2", table
        assert table["head"][3].endswith("(mDa)" if unit == "mda" else "(ppm)"), table
        assert table["rows"] == [[mass, "C2", "1", error, "", "ctx.ms2.ambiguous"],
                                 [mass, "C2", "2", error, "", "ctx.ms2.charge"]], table
    button.click()
    expect(page.locator('[name="adduct"]')).to_have_value("[M+Cl]-")
    assert not errors, errors


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        run(browser.new_page())
        print("OK")
