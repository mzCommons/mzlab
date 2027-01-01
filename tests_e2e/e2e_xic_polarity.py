"""The XIC dialog requests only compatible scans for a signed ion (#10580)."""
# covers: mzlab/web/pannelli.js, mzlab/web/xic-nomi.js, mzlab/web/grafici.js, mzlab/web/explore.js
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def run(page):
    page.set_content("""<dialog id="xicdlg"><div id="xic-rows"></div><span id="xic-err"></span>
      <select id="xic-file"></select><button id="xic-add"></button>
      <button id="xic-go"></button><button id="xic-no"></button></dialog>""")
    page.add_script_tag(path=str(WEB / "xic-nomi.js"))
    panels = (WEB / "pannelli.js").read_text()
    graphs = (WEB / "grafici.js").read_text()
    page.add_script_tag(content=panels[panels.index("const numMz ="):panels.index("\n}", panels.index("function openXic(")) + 2])
    page.add_script_tag(content=graphs[graphs.index("async function rawSeries("):].split("\n}", 1)[0] + "\n}")
    session = (WEB / "explore.js").read_text()
    page.add_script_tag(content=session[session.index("function panelRec("):].split("\n}", 1)[0] + "\n}")
    # Stub the formula and extraction routes, recording requests before any display filtering.
    page.evaluate("""() => {
      const files = ["positive", "negative", "unknown", "mixed"].map((polarity,k) => ({k, polarity, label: String(k)}));
      const same = x => x;
      Object.assign(window, {
        Q: s => document.querySelector(s), E: {files, panels: [], seq: 1}, I18N: {t: same},
        tabNuovo: () => "ms1", tabFiles: () => files, scanFiles: same, shownFor: () => files,
        fmtFormula: same, h: String.raw, loadScript: async () => {}, CAMPI: {num: Number}, numIt: Number,
        getFormula: async (formula, adduct) => ({formula, adduct, mz: adduct.endsWith("+") ? 101 : 99}),
        addPanel: (type, opts) => window.panel = {type, ...opts}, openWithUndo: same, suTab: same, reveal: same,
        savedExclusions: same, SIMUI: {areaOf() {}, xicLook() {}, style: () => ({})}, calls: [],
        getXic: async (k, mz) => { calls.push([k, mz]); return {rt: [], y: []}; }
      });
    }""")
    for high in (False, True):
        signs, calls, numeric = page.evaluate("""async high => {
          window.HR = high ? {xicFiles: tabFiles, isHr: () => true, ionText: String, dec: () => 5,
            ionTrace: mz => ({mz, ion: true}), xicArgs: (f,t) => [t.mz, 0.01]} : null;
          calls.length = 0;
          await openXic(null, {formula: "C5H8O2", adduct: "[M+H]+", adducts: ["[M+H]+", "[M-H]-"], diretto: true});
          await rawSeries(panel);
          const signs = panelRec(panel).traces.map(t => t.polarity), signed = calls.splice(0);
          await openXic(null, {mz: 100, adduct: "[M+H]+", diretto: true});
          await rawSeries(panel);
          return [signs, signed, calls.map(([k]) => k)];
        }""", high)
        assert signs == ["positive", "negative"], signs
        assert numeric == [0, 1, 2, 3], numeric
        pos, neg = (101, 99) if high else (101.3, 99.3)
        assert calls == [[0, pos], [1, neg], [2, pos], [2, neg], [3, pos], [3, neg]], calls


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        run(browser.new_page())
        print("OK")
