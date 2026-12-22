"""The noise cells the page shows for a noise region are the ones `peak table --columns noise` writes (INT-NOISE-PARITY, #5903).
One MRM panel (api/manint) and two XIC panels (api/mantraces) on synthetic files. A noise region of the window's own sample (`noise_scope` file) and a
trace-wide region are both read. The page asks the engine with the windows it builds: the same windows go to the CLI, and every noise cell
(noise_scans, noise_sd, noise_flag) must match as text, then the facts drawn on the chart and the cells of the table must be those cells, at
three window sizes, with a clean console."""
# covers: mzlab/web/noise-info.js, mzlab/web/integrazioni-manuali.js, mzlab/web/integrazioni-tracce.js, crates/mzlab-core/src/manint_noise.rs
import csv
import io
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import parse_qs, urlparse

import numpy as np

from cli_cmd import cli_command
from lib import ROOT, Run, free_port, open_kind, ready, sync_playwright, wait_for_js
from lib_hr import load

sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds
from dati_sintetici import _chrom, _write
from synthetic_data_jagged import trace

NOISE = ["noise_scans", "noise_sd", "noise_flag"]
SIZES = [(1280, 800), (1440, 900), (1180, 820)]      # desktop 1280 and 1440, tablet landscape
MRM = "E.panels.find(p => p.type === 'mrm')"
XIC = "E.panels.filter(p => p.type === 'xic')"


def mrm_file(path, scale):
    """The jagged MRM trace of the other integration tests, scaled so the two samples measure different noise."""
    t, y, _ = trace("singles", 3)
    y = y * scale
    cid = "SRM SIC Q1=300.1 Q3=150.1 sample=1 period=1 experiment=1 transition=0 ce=20 name=isolated"
    pol = '<cvParam cvRef="MS" accession="MS:1000130" name="positive scan" value=""/>'
    _write(path, [], [_chrom(0, "TIC", t, y), _chrom(1, cid, t, y, pol)])


class Seen:
    """The last call of the page to each of the two engine routes that build the table, as the page made it (the routes are answered inside the page,
    so the fetch is wrapped there)."""

    def __init__(self, page):
        self.page = page

    def hook(self):
        self.page.evaluate("""() => {
            if (window.__seen) return;
            window.__seen = {};
            const f = window.fetch;
            window.fetch = function (u, o) {
                const s = String(u && u.url || u);
                if (s.includes('api/manint?')) window.__seen.manint = s;
                else if (s.includes('api/mantraces')) window.__seen.mantraces = o && o.body;
                return f.apply(this, arguments);
            };
        }""")

    @property
    def manint(self):
        return self.page.evaluate("window.__seen.manint || null")

    @property
    def mantraces(self):
        return self.page.evaluate("window.__seen.mantraces || null")


def cells(text):
    """The noise cells of a table, one tuple per row, as the text of the CSV."""
    rows = list(csv.DictReader(io.StringIO(text)))
    assert rows and all(c in rows[0] for c in NOISE), (rows[:1], "the table has no noise columns")
    return [tuple(r[c] for c in NOISE) for r in rows]


def facts(page, panels):
    """The facts the chart draws for each window of the panels (noise-info.js) with the text of its line, as tuples like the CLI cells."""
    return page.evaluate(f"""() => {{
        const out = [];
        for (const p of {panels}) for (const it of p.ints) {{
            const f = NOISEINFO.fact(p, it);
            out.push(f ? [String(f.n), f.sd === null ? '' : f.sd, f.flags.join(';'), NOISEINFO.line(p, it), f.sd === null ? '' : nzFmt(f.sd)] : null);
        }}
        return out;
    }}""")


def same_cells(shown, expected):
    """Equal as text: a number the page read back (+text) must print as the CLI printed it, so a digit that differs fails here."""
    assert len(shown) == len(expected), (shown, expected)
    for (n, sd, flag), cli in zip(shown, expected):
        assert (n, flag) == (cli[0], cli[2]), (shown, expected)
        assert (sd == "" and cli[1] == "") or float(sd) == float(cli[1]), (shown, expected)


def check_facts(page, panels, expected):
    """Every window of the panels has a fact, the multiset of facts is the multiset of CLI cells, and the chart line says them."""
    got = facts(page, panels)
    assert got and all(got), ("a window without a noise fact", got)
    lines = sorted((str(f[0]), f[1] if f[1] == "" else float(f[1]), f[2]) for f in got)
    cli = sorted((c[0], c[1] if c[1] == "" else float(c[1]), c[2]) for c in expected)
    assert lines == cli, (lines, cli)
    for n, sd, _flags, line, sd_text in got:
        assert f" {n} " in f" {line} " or str(n) in line, line
        if sd != "":
            assert sd_text in line, (sd_text, line)
    return [f[3] for f in got]


def run_cli(folder, args, windows):
    """`peak table ... --columns noise` on the windows the page built (they carry the columns the page asked for, noise among them)."""
    bounds = folder / "windows.json"
    bounds.write_text(windows)
    assert "noise" in json.loads(windows).get("columns", []), "the page did not ask for the noise columns"
    out = subprocess.run(cli_command() + ["peak", "table", *args, "--windows", str(bounds)], capture_output=True, text=True, cwd=ROOT)
    assert out.returncode == 0, (out.returncode, out.stderr[-400:])
    return out.stdout


def sizes(page, check):
    """The same facts and the same line at each width, after a redraw."""
    first = None
    for w, h in SIZES:
        page.set_viewport_size({"width": w, "height": h})
        page.evaluate("redrawAll()")
        ready(page)
        now = check()
        assert first is None or now == first, (w, now, first)
        first = now


def turn_on(page):
    page.evaluate("INTOPT.sn = true")      # the S/N switch of the card: with a noise region it asks for the noise columns too
    page.evaluate("loadScript('noise-info.js')")
    wait_for_js(page, "typeof NOISEINFO !== 'undefined'")


def check_mrm(folder, run):
    names = [folder / f"Noise-{i}.mzML" for i in (1, 2)]
    for i, path in enumerate(names, 1):
        mrm_file(path, i)
    with sync_playwright() as pw:
        page = run.page(pw)
        seen = Seen(page)
        load(page, names, 4000, 2)
        open_kind(page, "mrm")
        page.evaluate("E.files.forEach(f => f.vis = true); syncBrowse(); redrawAll()")
        ready(page)
        wait_for_js(page, f"{MRM}?._a?.sr?.length === 2")
        page.evaluate("loadScript('m:integra-tutti.js')")
        page.evaluate(f"INTTUTTI.run({MRM})")
        wait_for_js(page, f"{MRM}.ints.length >= 4 && {MRM}.ints.every(i => Number.isFinite(i.area))", timeout=90000)
        seen.hook()
        turn_on(page)
        # a trace-wide region (the legacy pick of the trace), then a region of the window's own sample on two windows: a long one and one with too few scans
        page.evaluate(f"""() => {{
            const p = {MRM}, ints = [...p.ints].sort((a, b) => a.id - b.id);
            p.noise = {{ ...(p.noise || {{}}), [ints[0].ion]: [1.0, 1.8] }};
            NOISEINFO.pick(p, ints[0], [0.1, 0.9]);
            NOISEINFO.pick(p, ints[ints.length - 1], [0.10, 0.12]);
            MANINT.sync();
        }}""")
        wait_for_js(page, "MANINT.state().csv.includes('noise_scans')", timeout=60000)
        wait_for_js(page, f"{MRM}.ints.every(i => NOISEINFO.fact({MRM}, i))", timeout=60000)
        ready(page)
        url, state = seen.manint, page.evaluate("MANINT.state()")
        assert url, "the page never asked api/manint"
        query = parse_qs(urlparse(url).query)
        windows = query["w"][0]
        wins = json.loads(windows)["windows"]
        assert any(w.get("noise_scope") == "file" for w in wins) and any("noise" in w and "noise_scope" not in w for w in wins), wins
        files = [str(folder / n) for n in state["names"]]
        assert [int(k) for k in query["k"][0].split(",")] == sorted(int(k) for k in query["k"][0].split(",")) and len(files) == 2, query
        expected = cells(run_cli(folder, files, windows))
        assert any(c[2] for c in expected) and any(c[2] == "" and c[0] for c in expected), expected      # a flagged and a clean region
        same_cells(cells(state["csv"]), expected)
        cells_page = check_facts(page, MRM_ARR, expected)
        # a region that two traces share is one band on the chart, not one per trace
        bands = page.evaluate(f"""() => {{
            const p = {MRM}, a = p._a, noop = () => {{}}, boxes = [], texts = [];
            const g = {{ save: noop, restore: noop, beginPath: noop, rect: noop, clip: noop, fillRect: (...r) => boxes.push(r), fillText: t => texts.push(t) }};
            const same = p.ints.map(i => ({{ ...i, nz: {{ z: [1.0, 1.8], scope: 'trace' }} }}));
            NOISEINFO.bands(p, g, same, a.sr, a.X, a.H, a.W - M.r);
            const one = boxes.length;
            same[0].nz = {{ z: [0.1, 0.9], scope: 'file' }};
            NOISEINFO.bands(p, g, same, a.sr, a.X, a.H, a.W - M.r);
            return {{ one, two: boxes.length - one, texts }};
        }}""")
        assert bands["one"] == 1 and bands["two"] == 2 and len(bands["texts"]) == 3, bands
        # the card of the table shows the same cells
        page.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))")
        wait_for_js(page, "!!document.querySelector('#manint-b table')")
        shown = page.evaluate("""() => {
            const head = [...document.querySelectorAll('#manint-b thead th')].map(e => e.textContent.trim());
            const want = ['noise.h.scans', 'noise.h.sd', 'noise.h.flag'].map(k => I18N.t(k));
            const at = want.map(w => head.indexOf(w));
            return { at, rows: [...document.querySelectorAll('#manint-b tbody tr')].map(r => at.map(i => i < 0 ? null : r.children[i].textContent.trim())) };
        }""")
        assert all(i >= 0 for i in shown["at"]), shown
        sd_text = page.evaluate("(rows) => rows.map(r => /^-?\\d(\\.\\d+)?E[+-]\\d+$/.test(r[1]) ? I18N.sciE(Number(r[1])) : r[1])", [list(c) for c in expected])
        want = sorted((c[0], s, c[2]) for c, s in zip(expected, sd_text))
        assert sorted(tuple(r) for r in shown["rows"]) == want, (shown["rows"], want)
        sizes(page, lambda: facts(page, MRM_ARR))
        assert not [e for e in run.errs if e[0] in ("pageerror", "console.error")], run.errs
        print("OK MRM panel: noise cells of the page = peak table --columns noise (own-sample and trace-wide region, few scans flag)")


MRM_ARR = f"[{MRM}]"


def check_xic(folder, run):
    full = folder / "A_FullMass-t30.mzML"
    ds.full_scan(full, 30, np.random.default_rng(2026))
    with sync_playwright() as pw:
        page = run.page(pw)
        seen = Seen(page)
        load(page, [full], 4000, 1)
        for i, mz in enumerate(("364", "305")):
            page.evaluate("openXic(null)")
            page.wait_for_selector("#xic-mz")
            page.fill("#xic-mz", mz)
            page.select_option("#xic-file", index=1)
            page.click("#xic-go")
            ready(page)
            wait_for_js(page, f"{XIC}.length === {i + 1} && !!{XIC}[{i}]._a?.sr?.length", timeout=90000)
        seen.hook()
        turn_on(page)
        # panel 0: a trace-wide region; panel 1: a region of the window's own sample. One window each, on the peak of the ion.
        page.evaluate(f"""async () => {{
            const [a, b] = {XIC}, rts = [14.3, 14.7];
            [a, b].forEach((p, i) => {{ p.ints = []; autoInt(p, p._a.sr[0], rts[i]); draw(p); }});
        }}""")
        wait_for_js(page, f"{XIC}.every(p => p.ints.length === 1 && Number.isFinite(p.ints[0].area))", timeout=60000)
        page.evaluate(f"""async () => {{
            const [a, b] = {XIC};
            if (typeof MANINT === "undefined") await loadScript("m:integrazioni-manuali.js");   // the manual-integrations module loads lazily: not always there yet
            a.noise = {{ ...(a.noise || {{}}), [a.ints[0].ion]: [2.0, 6.0] }};
            NOISEINFO.pick(b, b.ints[0], [8.0, 12.0]);
            MANINT.sync();
        }}""")
        wait_for_js(page, "MANTR.csv().includes('noise_scans')", timeout=60000)
        wait_for_js(page, f"{XIC}.every(p => NOISEINFO.fact(p, p.ints[0]))", timeout=60000)
        ready(page)
        body = json.loads(seen.mantraces)
        wins = json.loads(body["windows"])["windows"]
        assert any(w.get("noise_scope") == "file" for w in wins) and any("noise" in w and "noise_scope" not in w for w in wins), wins
        traces = folder / "traces.json"
        traces.write_text(body["files"])
        expected = cells(run_cli(folder, ["--traces", str(traces)], body["windows"]))
        assert all(c[0] for c in expected) and any(c[1] for c in expected), expected      # both regions measured something
        same_cells(cells(page.evaluate("MANTR.csv()")), expected)
        check_facts(page, XIC, expected)
        sizes(page, lambda: facts(page, XIC))
        assert not [e for e in run.errs if e[0] in ("pageerror", "console.error")], run.errs
        print("OK XIC panels: noise cells of the page = peak table --columns noise (own-sample and trace-wide region)")


with TemporaryDirectory() as tmp:
    for name, check in (("mrm", check_mrm), ("xic", check_xic)):
        run = Run(port=free_port(), wd=str(Path(tmp) / f"wd_{name}"))
        try:
            check(Path(tmp), run)
        finally:
            run.close()
