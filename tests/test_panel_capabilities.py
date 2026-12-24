"""Exercise the actual panel actions, HR profiles and DDA pairing in one classic-script context.
Only the UI shell and the data loader are stand-ins. All files are synthetic.
"""
from pathlib import Path
import subprocess

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"

SESSION = """
const assert = require("node:assert/strict");
const E = {files: [], cur: 0, panels: []}, UIP = {hrDec: 4, hrPpm: 7};
const I18N = {t: key => key}, window = globalThis;
const document = {addEventListener() {}, createElement: () => ({}), head: {appendChild() {}}};
const setTimeout = () => {}; // no lazy menu loader
const tabFiles = kind => E.files.filter(f => !f.gone && f.kind === kind);
const plotFiles = p => p._a.sr.map(s => E.files[s.k]).filter(Boolean);
window.hasScanData = () => ESP.voci.some(v => v.spettri && tabFiles(v.id).length);
for (const name of ["esperimenti", "azioni", "azioni-barra", "hr", "dda", "tabs", "libreria"]) {
    const file = name + ".js";
    require("node:vm").runInThisContext(require("node:fs").readFileSync(file, "utf8"), {filename: file});
}
const high = {hr: true, dec: 5, tol: 10, unit: "ppm"};
function add(file, prof1, prof2, kind = "full") {
    const f = {file, prof1, prof2, kind, lv: kind === "ms2" ? 2 : 1, k: E.files.length};
    E.files.push(f);
    return f;
}
const spectrum = (f, level) => ({view: "spec", k: 0, p: {k: f.k, level, _dws: true}});
const why = (id, c) => AZIONI.why(AZIONI.get(id), c);
"""


def check(code):
    subprocess.run(["node", "-"], cwd=WEB, input=SESSION + code, text=True, check=True)


def test_pinned_spectra_and_drawn_traces_in_both_load_orders():
    check("""
    for (const hrFirst of [true, false]) {
        E.files = [];
        const pair = hrFirst ? ["high", "low"] : ["low", "high"];
        for (const name of pair) add(name, name === "high" ? high : HR.LOW, HR.LOW);
        const hr = E.files.find(f => f.file === "high");
        const lr = E.files.find(f => f.file === "low");
        E.cur = lr.k;
        assert.equal(why("panel.ddaw", spectrum(hr)), "why.ms2f");
        const chart = {view: "chrom", p: {_a: {sr: [{k: hr.k}]}}};
        assert.equal(why("panel.ms2tri", chart), "why.ms2f");
        chart.p._a.sr.push({k: lr.k});
        assert.equal(why("panel.ms2tri", chart), "");
        assert.equal(why("panel.ms2tri", {...chart, k: hr.k}), "why.ms2f");
        E.cur = hr.k;
        assert.equal(why("panel.ddaw", spectrum(lr)), "");
        hr.gone = true;
        assert.equal(NEEDS.capabilities(chart).file, lr);
        assert.equal(NEEDS.capabilities(spectrum(hr)), null);
        assert.equal(why("panel.ddaw", spectrum(lr)), "");
    }
    """)


def test_mixed_levels_follow_the_spectrum_and_trace_filter_without_changing_precision():
    check("""
    const trap = {hr: false, dec: 2, tol: 0.5, unit: "Da"};
    const f = add("hybrid#MS1", high, trap);
    const c = spectrum(f, 1);
    assert.equal(why("panel.ms2mk", c), "why.ms2f");
    c.p.level = 2;
    assert.equal(why("panel.ms2mk", c), "");
    assert.equal(NEEDS.capabilities(c).hr, false);
    const trace = {view: "xic", p: {k: f.k, flv: 2}};
    assert.equal(why("panel.ms2tri", trace), "");
    trace.p.flv = 1;
    assert.equal(why("panel.ms2tri", trace), "why.ms2f");
    assert.equal(HR.fmt(f, 1, 200), "200.0000");
    assert.equal(HR.fmt(f, 2, 200), "200.00");
    assert.deepEqual(HR.xicArgs(f, {ion: true, mz: 200}), [200, 200 * 7 * 1e-6]);
    assert.deepEqual(HR.xicArgs(f, {mz: 200, w: 0.25}), [200, 0.25]);
    """)


def test_identification_requires_a_matching_product_even_for_low_resolution_surveys():
    check("""
    const f = add("hybrid#MS1 pos", HR.LOW, high);
    f.polarity = "positive";
    const c = {view: "chrom", k: f.k, p: {flv: 1}};
    const action = AZIONI.get("chrom.identAll");
    assert.equal(AZIONI.shown(action, c), true);
    assert.equal(NEEDS.capabilities(c).hr, false);
    assert.equal(AZIONI.why(action, c), "why.ms2f");
    const other = add("hybrid#MS2 neg", HR.LOW, high, "ms2");
    other.polarity = "negative";
    assert.equal(AZIONI.why(action, c), "why.ms2f");
    const product = add("hybrid#MS2 pos", HR.LOW, high, "ms2");
    product.polarity = "positive";
    assert.equal(AZIONI.ready(action, c), true);
    product.gone = true;
    const row = AZIONI.forContext(c).find(row => row.id === action.id);
    assert.deepEqual([row.off, row.dim, row.tip], [false, true, "why.ms2f"]);
    """)


def test_session_needs_and_same_file_products_after_removal_and_undo():
    check("""
    const f = add("survey#MS1", high, HR.LOW);
    const c = spectrum(f), action = AZIONI.get("panel.ddaw");
    const other = add("other#MS2", HR.LOW, HR.LOW, "ms2");
    other.ms2_exps = [{prec: 200, n: 1}];
    assert.equal(AZIONI.lacks("ms2lr"), "");
    assert.equal(why("spec.ms2", c), "why.ms2f");
    const product = add("survey#MS2", high, HR.LOW, "ms2");
    assert.equal(AZIONI.ready(action, c), true);
    product.gone = true;
    assert.equal(AZIONI.ready(action, c), false);
    assert.equal(AZIONI.lacks("ms2f", f), "why.ms2f");
    AZIONI.run(action.id, c); // disabled even when the previous scan still has a list
    assert.equal(AZIONI.lacks("ms2lr"), "");
    other.gone = true;
    assert.equal(AZIONI.lacks("ms2lr"), "why.ms2");
    product.gone = false;
    assert.equal(AZIONI.ready(action, c), true);
    """)


def test_no_data_and_transition_only_session():
    check("""
    const c = spectrum({k: 0});
    assert.equal(why("panel.ddaw", c), "why.ms2f");
    assert.equal(AZIONI.lacks("scans"), "why.scans");
    assert.equal(AZIONI.lacks("mrm"), "why.mrm");
    add("transitions", null, null, "mrm");
    assert.equal(AZIONI.lacks("mrm"), "");
    assert.equal(AZIONI.lacks("full"), "why.full");
    assert.equal(AZIONI.lacks("scans"), "why.scans");
    const f = add("no-profile");
    assert.equal(NEEDS.capabilities(spectrum(f)).hr, false);
    assert.equal(AZIONI.lacks("scans"), "");
    assert.equal(AZIONI.lacks("full"), "");
    f.gone = true;
    assert.equal(AZIONI.lacks("scans"), "why.scans");
    assert.equal(AZIONI.lacks("full"), "why.full");
    """)


def test_identify_all_reads_the_matching_product_and_passes_its_sign_to_search():
    check("""
    {
    const src = require("node:fs").readFileSync("libreria-finestra.js", "utf8");
    // Run the real query builder and action. Stop at the library boundary, before rendering results.
    const empty = () => "", W_ = window, t = key => key, raw = empty, h = empty, head = empty;
    const dialog = () => ({open: true, querySelector: () => ({})});
    const thrHtml = empty, loadScript = empty, noLibrary = () => false, winOf = () => ({ppm: 5, frag: 0.01});
    window.LIBALL = {query: q => q, precursor: (f, dda, i, prec) => ({prec}), pack: queries => ({queries}), intensities: empty, dockBtn: empty, is: empty};
    const requests = [], queries = [], messages = [];
    const info = text => messages.push(text);
    const LIB = () => ({profOf: () => ({v: 5}), call(op, payload) {
        queries.push([op, payload.queries[0].pol]);
        throw Error("stop after search");
    }});
    const J = url => {
        requests.push(url);
        return url.startsWith("api/dda") ? {sid: [1], tgt: [123]} :
            {n: 1, scans: [{sid: 1, rt: 1, mz: [23], y: [3]}]};
    };
    const identify = eval(src.slice(src.indexOf("async function readQueries("),
        src.indexOf("function gotoScan(")) + "; identifyAll");
    (async () => {
        for (const sign of ["positive", "negative"]) for (const reverse of [false, true]) {
            E.files = [];
            const f = add("pair#MS1", high, HR.LOW);
            f.polarity = sign;
            const c = {view: "chrom", k: f.k, p: {flv: 2}};
            const action = AZIONI.get("chrom.identAll");
            assert.equal(AZIONI.ready(action, c), false);
            const products = (reverse ? ["negative", "positive"] : ["positive", "negative"]).map(pol =>
                Object.assign(add("pair#" + pol, high, HR.LOW, "ms2"), {polarity: pol}));
            const product = products.find(p => p.polarity === sign);
            assert.equal(AZIONI.ready(action, c), true);
            await identify(f.k);
            assert.deepEqual(requests.splice(0), ["api/dda?k=" + product.k,
                "api/spectra?k=" + product.k + "&i0=0&i1=59&level=2"]);
            assert.deepEqual(queries.splice(0), [["searchAll", sign === "negative" ? -1 : 1]]);
            product.gone = true;
            assert.equal(AZIONI.ready(action, c), false);
            await identify(f.k);
            assert.equal(messages.pop(), "lib.noMs2");
            product.gone = false;
            f.polarity = "unknown";
            await identify(f.k);
            assert.equal(messages.pop(), "lib.noMs2");
            assert.deepEqual(requests, []);
        }
        E.files = [];
        const f = add("single#MS1", high, high);
        f.polarity = "unknown";
        add("single#MS2", high, high, "ms2").polarity = "negative";
        await identify(f.k);
        assert.deepEqual(queries, [["searchAll", -1]]);
    })().catch(error => { console.error(error); process.exitCode = 1; });
    }
    """)


def test_identify_all_searches_the_isolated_ion():
    check("""
    {
    const src = require("node:fs").readFileSync("libreria-finestra.js", "utf8");
    const all = require("node:fs").readFileSync("libreria-tutti.js", "utf8");
    const W_ = {LIBALL: {query: q => q}}, t = key => key, E = {files: [{}]};
    W_.LIBALL.precursor = eval("(" + all.slice(all.indexOf("function precursor("), all.indexOf("/** The queries as the worker")) + ")");
    let dda;
    const J = url => url.startsWith("api/dda") ? dda :
        {n: 1, scans: [0, 1].map(i => ({sid: i + 1, rt: 1, mz: [23], y: [3]}))};
    const read = eval(src.slice(src.indexOf("async function readQueries("),
        src.indexOf("function gotoScan(")) + "; readQueries");
    const precursors = async d => { dda = {sid: [1, 2], ...d}; return (await read(() => 0, 1, () => {})).map(q => q.prec); };
    (async () => {
        // the second scan isolated an isotope peak: its ion is searched, not the centre of the window
        const tgt = [402.1391, 501.2534], prec = [400.1234, 500.25];
        assert.deepEqual(await precursors({tgt, prec, ion: [402.1391, 500.25]}), [402.1391, 500.25]);
        assert.deepEqual(await precursors({tgt, prec}), prec);
        assert.deepEqual(await precursors({tgt, prec: [null, 500.25]}), [402.1391, 500.25]);
    })().catch(error => { console.error(error); process.exitCode = 1; });
    }
    """)
