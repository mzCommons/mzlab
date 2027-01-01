"""DAD labels follow the sampled wavelengths without changing saved integration keys."""
# covers: mzlab/web/xwc.js, mzlab/web/titoli.js, mzlab/web/grafici.js, mzlab/web/integrazioni-tracce.js
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def run(page):
    page.set_content('<div class="ctl"><button data-o="kind"><span class="can-bt"></span></button></div><span class="ttl"></span>')
    page.evaluate("""() => {
      window.E = {files: [0, 1].map(k => ({k, label: "Run " + k, file: "File" + k})), panels: []};
      Object.assign(window, {
        ESP: {mrm: () => false}, I18N: {t: (key, o) => o?.nm ? "XWC " + o.nm + " nm" : o?.v || key},
        tabFiles: () => [], shownFor: p => E.files, isAnalog: () => false, kindUp: () => "XWC",
        fwidth: () => 1, shifted: (p,x) => x, PAL: ["red", "blue"], xwc: async () => XWC,
        getChrom: async (k, kind, lv, a) => ({rt:[1,2], y:[3,4],
          nm0:a === 254 ? 252 + k : 280, nm1:a === 254 ? 252 + k : 284}),
        FILEMEM: {map: () => new Map()}, SAMPLES: {kindOf: () => "sample"},
        CANALI: {on: () => false, areaUnitOf: () => "mAU s"}, ptitle: () => "DAD"
      });
    }""")
    page.add_script_tag(path=str(WEB / "titoli.js"))
    page.evaluate("""async code => {
      const url = URL.createObjectURL(new Blob([code], {type: "text/javascript"}));
      window.XWC = await import(url);
      URL.revokeObjectURL(url);
    }""", (WEB / "xwc.js").read_text())
    graphs = (WEB / "grafici.js").read_text()
    page.add_script_tag(content=graphs[graphs.index("async function rawSeries("):].split("\n}", 1)[0] + "\n}")
    table = (WEB / "integrazioni-tracce.js").read_text()
    page.add_script_tag(content=table[:table.index("async function sync(")])
    result = page.evaluate("""async () => {
      const p = {id: 1, kind: "pda", type: "chrom", el: document.body, mz0:254, mz1:254, xw:[[279,285]],
        ints:[{k:0, key:"c|0|pda", ion:"XWC"}, {k:0, key:"c|0|pda|279-285", ion:"279–285 nm"}]};
      const sr = await rawSeries(p);
      p._a = {sr};
      const q = {...p, id:2, mz0:280, mz1:284, xw:[], ints:p.ints.slice(0,1)};
      q._a = {sr:await rawSeries(q)};
      E.panels = [p,q];
      const b = build();
      XWC.refresh?.(p);
      return {title:TITOLI.nome(p), button:document.querySelector(".can-bt").textContent,
        names:sr.map(s=>s.name), ions:sr.map(s=>s.ion), keys:sr.map(s=>s.key),
        channels:JSON.parse(filesJson(b))[0].transitions.map(t=>t.label), indices:b.wins.map(w=>w.tr)};
    }""")
    assert result["title"] == result["button"] == "XWC 252, 253 nm", result
    assert result["names"] == ["Run 0 · 252 nm", "Run 1 · 253 nm", "Run 0 · 280–284 nm", "Run 1 · 280–284 nm"]
    assert result["ions"] == ["XWC", "XWC", "279–285 nm", "279–285 nm"]
    assert result["keys"] == ["c|0|pda", "c|1|pda", "c|0|pda|279-285", "c|1|pda|279-285"]
    assert result["channels"] == ["XWC 252 nm", "XWC 280–284 nm", "XWC 280–284 nm"]
    assert result["indices"] == [0, 1, 2]


if __name__ == "__main__":
    with sync_playwright() as pw:
        run(pw.chromium.launch().new_page())
        print("OK")
