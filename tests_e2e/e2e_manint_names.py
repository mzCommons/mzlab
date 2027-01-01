"""Split maker files keep their source name in the integration card, clipboard and downloads."""
# covers: mzlab/web/integrazioni-manuali.js, mzlab/web/integrazioni-tracce.js, mzlab/web/integrazioni-campione.js
import csv
from pathlib import Path
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"
ENGINE = """channel,sample,time_min,label,apex_rt_min,area,start_min,end_min,height,snr,baseline,overlap,pv,origin,sample_id,file,shift_min,panel,conc,conc_unit,area_unit,below,correction
ion,run.mzML#MS1 pos,,,2,42,1,3,3,,zero,,,manual,0,"run, one.raw",,XIC,,,counts,0,
ion,run.mzML#MS1 neg,,,2,32,1,3,2,,zero,,,manual,1,"run, one.raw",,XIC,,,counts,0,
ion,plain.mzML#MS1 neg,,,2,22,1,3,1,,zero,,,manual,2,plain.mzML#MS1 neg,,XIC,,,counts,0,
"""
EXPECTED = ["run, one.raw#MS1 pos", "run, one.raw#MS1 neg", "plain.mzML#MS1 neg"]


def run(browser):
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.route("https://test.invalid/**", lambda route: route.fulfill(
        path=WEB / route.request.url.split("/")[-1], content_type="application/javascript"
    ) if route.request.url.endswith(".js") else route.fulfill(
        body='<div id="v-workspace" data-work="panels"><section id="manint"></section></div>', content_type="text/html"))
    page.goto("https://test.invalid/")
    page.add_script_tag(url="/html-sicuro.js")
    page.evaluate("""async csv => {
      const files = ["run.mzML#MS1 pos", "run.mzML#MS1 neg", "plain.mzML#MS1 neg"].map(file => ({file}));
      const panel = {id: 1, title: "XIC", ints: files.map((f,k) => ({k,key:String(k),ion:"ion",a:1,b:3,bm:"zero"})),
        _a: {sr: files.map((f,k) => ({key:String(k),x:[1,2,3],y:[0,3,0]}))}};
      Object.assign(window, {
        FRAME: {next: fn => requestAnimationFrame(fn)}, E: {files, panels: [panel]}, ICON: {}, SAMPLES_DOC: {doc: () => ({samples:[]}), kindOf: () => "sample"},
        SAMPLES: {kindOf: () => "sample"}, CANALI: {areaUnitOf: () => "counts x s"}, ESP: {mrm: () => false},
        ptitle: t => t, FILEMEM: {map: () => new Map()}, nearIdx: (xs,t) => xs.indexOf(t),
        I18N: {t: (key,p) => p.s || key}, timeTag: () => "", fetch: async () => new Response(csv),
        PROV: {tsv: s => s}, clipboardCopy: data => { window.copied = data["text/plain"]; },
        dl: (_,text) => { window.downloaded = text; }, dlx: (_,sheets) => { window.sheets = sheets; }
      });
      await import("/integrazioni-tracce.js");
      await import("/integrazioni-manuali.js");
      await MANINT.now();
    }""", ENGINE)
    assert page.locator("tr[data-xgo] td:nth-child(3)").all_text_contents() == EXPECTED
    assert page.locator("[data-xdel]").count() == 3
    for attr in ("dl", "copy", "xlsx"):
        page.locator(f"[data-{attr}]").click()
    assert [row[1] for row in csv.reader(page.evaluate("downloaded").splitlines()[1:])] == EXPECTED
    assert [row[1] for row in page.evaluate("sheets[0].rows")] == EXPECTED
    assert [line.split("\t")[1] for line in page.evaluate("copied").splitlines()[1:]] == EXPECTED
    assert page.evaluate("MANINT.copyList(1, 1)")
    assert [line.split("\t")[1] for line in page.evaluate("copied").splitlines()[1:]] == EXPECTED
    assert page.evaluate("MANTR.csv()") == ENGINE
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        run(pw.chromium.launch())
        print("OK")
