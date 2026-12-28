"""Synthetic source and trace decisions using the real action registry and channel cache.
The resolver is independent of the commands that will eventually consume it.
"""
from test_panel_capabilities import check


SETUP = """
const tools = NEEDS.sourceTools;
const COMMANDS = {handler() {}};
const ESC = {registra() {}};
const FILEMEM = {id: f => f.k};
const J = async url => E.files[Number(url.split("=")[1])].catalog;
for (const name of ["grafici", "canali"]) {
    const file = name + ".js";
    require("node:vm").runInThisContext(require("node:fs").readFileSync(file, "utf8"), {filename: file});
}
"""


def test_selected_source_in_both_orders_and_after_removal():
    check(SETUP + """
    for (const first of [high, HR.LOW]) {
        E.files = [];
        const a = add("a", first, HR.LOW);
        const b = add("b", first === high ? HR.LOW : high, HR.LOW);
        const [hr, lr] = first === high ? [a, b] : [b, a];
        E.cur = hr.k;
        const c = {view: "chrom", p: {_a: {sr: [{k: a.k}, {k: b.k}]}}};
        assert.equal(tools(c).hr, "available");
        assert.equal(tools({...c, k: lr.k}).hr, "unsupported");
        assert.equal(tools({view: "chrom", p: {ks: [lr.k]}}).hr, "unsupported");
        assert.equal(tools(spectrum(lr)).hr, "unsupported");
        hr.gone = true;
        assert.equal(tools(spectrum(hr)).scans, "unavailable");
        assert.equal(tools(c).hr, "unsupported");
        assert.equal(tools(c).scans, "available");
    }
    """)


def test_levels_and_unchanged_scientific_defaults():
    check(SETUP + """
    for (const pair of [[high, HR.LOW], [HR.LOW, high]]) {
        const f = add("mixed", ...pair);
        const snapshot = () => JSON.stringify([E, UIP, HR.prof(f, 1), HR.prof(f, 2),
            HR.tolDa(f, 175, 1), HR.tolDa(f, 175, 2)]);
        const before = snapshot();
        for (const level of [1, 2]) {
            for (const c of [spectrum(f, level), {view: "xic", p: {k: f.k, flv: level}}]) {
                const defaults = NEEDS.capabilities(c);
                assert.equal(tools(c).level, defaults.level);
                assert.equal(tools(c).hr === "available", defaults.hr);
            }
        }
        assert.equal(snapshot(), before);
    }
    """)


def test_selected_channel_and_scan_backing():
    check(SETUP + """
    (async () => {
        const f = add("signals", HR.LOW, high);
        const c = {view: "chrom", p: {type: "chrom", k: f.k, channels: ["tic"]}};
        assert.equal(tools(c).scans, "loading");
        f.catalog = {channels: ["tic", "sim", "srm", "an"].map(family =>
            ({group: family, family, has_spectra: false, ms_level: 0}))};
        await CANALI.canali(f.k);
        assert.equal(tools(c).scans, "unsupported");
        assert.equal(tools(c, "missing").trace, "unavailable");
        f.catalog.channels.push({group: "products", family: "dd", ms_level: 2, has_spectra: true});
        assert.equal(tools(c).scans, "available");
        c.p.channels.push("products");
        assert.equal(tools(c).scans, "unavailable");
        assert.equal(tools(c, "products").hr, "available");
        for (const family of ["sim", "srm", "an"]) {
            const t = tools(c, family);
            assert.equal(t.trace, "available");
            assert.equal(t.transitions, family === "an" ? "unsupported" : "available");
            assert.equal(t.scans, "unsupported");
            assert.equal(t.level, null);
        }
    })().catch(error => { console.error(error); process.exitCode = 1; });
    """)


def test_uv_matrix_indexing_and_auxiliary_traces():
    check(SETUP + """
    const f = add("detectors", high, high, "trace");
    const c = {view: "chrom", p: {k: f.k, kind: "pda"}};
    f._pre = true;
    assert.equal(tools(c).trace, "loading");
    f._pre = false;
    f.pda = true;
    assert.equal(tools(c).uvMap, "unavailable");
    f._pdaMap = null;
    assert.equal(tools(c).uvMap, "loading");
    for (const valid of [true, false]) {
        f._pdaMap = valid;
        assert.equal(tools(c).uvMap, valid ? "available" : "unsupported");
        assert.equal(tools(c).uv, "available");
        assert.equal(tools(c).scans, "unsupported");
    }
    c.p.kind = "press";
    f.analog = [{kind: "pressure"}];
    assert.equal(tools(c).uv, "unsupported");
    assert.equal(tools(c).trace, "available");
    assert.equal(tools(c).scans, "unsupported");
    const m = add("transitions", high, high, "mrm");
    const t = tools({view: "mrm", p: {k: m.k}});
    assert.equal(t.transitions, "available");
    assert.equal(t.scans, "unsupported");
    """)
