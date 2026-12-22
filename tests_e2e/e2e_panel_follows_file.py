"""What the page says about a panel follows the file it draws: the bar above the panels names the sample of every step from file to file, and the NL of a
high resolution spectrum is the intensity of its base peak in the file also when the axis is in percent. Example files of the site."""
# covers: mzlab/web/pbar.js, mzlab/web/banco.js
from lib import ROOT, Run, loaded, open_first, ready, sync_playwright, wait_for_js

EX = ROOT / "mzlab" / "web" / "esempi"


def errors(r):
    return [e for e in r.errs if e[0] in ("pageerror", "console.error")]


def bar_names_the_file_drawn(p):
    r = Run(port=8876, wd="/tmp/wd_follows_bar")
    try:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(EX / f"FullScan-{n}min.mzML") for n in (0, 5, 10)])
        loaded(pg); open_first(pg); ready(pg)
        wait_for_js(pg, "E.files.length === 3 && E.pending.length === 0")
        for i in (0, 1, 2, 1):
            pg.evaluate(f"(() => {{ const p = E.panels.find(q => q.type === 'chrom'); if (E.active !== p.id) setActive(p); activeFile(E.files[{i}].k); }})()")
            wait_for_js(pg, f"(() => {{ const a = E.panels.find(q => q.type === 'chrom')._a; return a && a.sr && a.sr.length === 1 && a.sr[0].k === E.files[{i}].k; }})()")
            ready(pg)
            want = pg.evaluate(f"E.files[{i}].label"); chip = pg.locator("#pbar .pbchip")
            assert want in chip.inner_text().replace("\n", ""), (i, want, chip.inner_text())
            assert want in chip.get_attribute("title"), (i, want)
        assert not errors(r), r.errs
    finally:
        r.close()


def nl_is_the_base_peak_of_the_file(p):
    r = Run(port=8875, wd="/tmp/wd_follows_nl")
    try:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(EX / "HRMS-10min.mzML")])
        loaded(pg); open_first(pg); ready(pg)
        spec = "E.panels.find(q => q.type === 'spec' && q._a && q._a.data && q._a.data[0])"
        wait_for_js(pg, f"!!{spec} && !!{spec}.el.querySelector('.bnl')?.textContent")
        read = f"""() => {{ const p = {spec}, d = p._a.data[0].d, top = Math.max(...(d.y0 || d.y));
            return {{ rel: !!d.y0, nl: p.el.querySelector('.bnl').textContent.replace(/^.*NL: /, ''), want: top.toExponential(2).replace('e+', 'E') }}; }}"""
        seen = set()
        for _ in range(2):
            v = pg.evaluate(read)
            assert v["nl"] == v["want"], v
            assert float(v["nl"]) > 100, v
            seen.add((v["rel"], v["nl"]))
            pg.evaluate(f"(() => {{ const p = {spec}; p.rel = !specRel(p); return draw(p); }})()"); ready(pg)
        assert {rel for rel, _ in seen} == {True, False} and len({nl for _, nl in seen}) == 1, seen
        assert not errors(r), r.errs
    finally:
        r.close()


with sync_playwright() as pw:
    bar_names_the_file_drawn(pw)
    nl_is_the_base_peak_of_the_file(pw)
print("OK the page follows the file of the panel")
