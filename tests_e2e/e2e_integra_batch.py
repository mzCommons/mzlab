"""Compare followed WASM peaks with an independent native integration.
Check the noise reference separately so a correct area cannot mask a spurious S/N.
"""
# covers: mzlab/web/integra-batch.js, mzlab/web/rust-bridge-info.js, crates/mzlab-core/src/manint.rs, crates/mzlab-core/src/manint_follow.rs, crates/mzlab-core/src/manint_fig.rs, crates/mzlab-core/src/peakq_lr.rs
import csv
import json
import math
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from cli_cmd import cli_command
from lib import ROOT, Run, free_port, sync_playwright


def table(page, files, windows):
    return page.evaluate("""async body => {
        const response = await fetch("api/mantraces", {method:"POST",
            headers:{"content-type":"application/json"}, body:JSON.stringify(body)});
        if (!response.ok) throw Error(await response.text());
        return response.text();
    }""", {"files": json.dumps(files), "windows": json.dumps(windows), "sums": False})


def trace(name, apex, height, rate):
    # Gaussian peak with sigma 3.2 s, on a small periodic background.
    rt = [i / rate for i in range(6 * rate)]
    y = [round(50 + i % 5 + height * math.exp(-0.5 * ((t - apex) * 60 / 3.2) ** 2), 1)
         for i, t in enumerate(rt)]
    return {"name": name + ".mzML", "transitions": [{"q1": 180.1, "rt": rt, "y": y}]}


def check_follow(page, folder):
    source = trace("source", 3, 80000, 75)
    target = trace("target", 3.3, 60000, 100)
    blank = trace("blank", 0, 0, 75)
    bounds = folder / "windows.json"
    traces = folder / "traces.json"
    traces.write_text(json.dumps([target]))
    bounds.write_text(json.dumps([dict(file=0, tr=0, a=3.1, b=3.5, baseline="zero")]))
    result = subprocess.check_output(cli_command() + [
        "peak", "table", "--traces", str(traces), "--windows", str(bounds)], text=True)
    reference, = csv.DictReader(result.splitlines())
    assert reference["origin"] == "manual" and float(reference["area"]) > 0, reference
    # Request indices differ from the live order used below. The native response must
    # map to the same target and bounds as its independent single-file integration.
    traces.write_text(json.dumps([target, blank, source]))
    bounds.write_text(json.dumps([dict(file=2, tr=0, a=2.8, b=3.2, baseline="zero")]))
    shifts = json.loads(subprocess.check_output(cli_command() + [
        "peak", "table", "--traces", str(traces), "--windows", str(bounds), "--shifts"]))
    for files in ([source, target, blank], [blank, target, source], [target, source], [source, blank]):
        windows = [dict(file=files.index(source), tr=0, a=2.8, b=3.2, baseline="zero", follow=True)]
        rows = list(csv.DictReader(table(page, files, windows).splitlines()))
        assert [r["file"] for r in rows] == [f["name"] for f in files], rows
        by_name = {r["sample"]: r for r in rows}
        assert by_name["source"]["origin"] == "manual", rows
        if blank in files:
            assert by_name["blank"]["origin"] == "no_peak", rows
        if target not in files:
            continue
        row = by_name["target"]
        assert row["origin"] == "shifted" and float(row["shift_min"]) == 0.3, row
        for key in ("start_min", "end_min", "apex_rt_min", "area", "height", "snr", "baseline"):
            assert row[key] == reference[key], (key, row, reference)
        assert row["area"] != by_name["source"]["area"], rows
    return shifts, reference


def check_identity(page, folder):
    ion = dict(id=7, q1=121, q3=80, ce=10, dwell=3, intensity_unit="counts per second")
    sim = dict(id=9, q1=121, q3=None, intensity_unit="number of detector counts")
    files = [
        dict(polarity="positive", transitions=[ion, sim]),
        dict(polarity="positive", transitions=[sim, dict(ion, id=8, name="renamed")]),
        dict(polarity="negative", transitions=[dict(ion, ce=11)]),
        dict(polarity="mixed", transitions=[dict(ion, polarity="+")]),      # the channel of a run that switches polarity tells its own
        dict(polarity="positive", transitions=[ion, dict(ion, id=8, polarity="unknown")]),
        dict(polarity="positive", transitions=[ion, dict(sim, id=7)]),
        dict(polarity="mixed", transitions=[ion]),
        dict(transitions=[ion]),
    ]
    for patch in [dict(q1=0), dict(q3=-1), dict(polarity="-"), dict(dwell="3"),
                  dict(intensity_unit="", unit="counts"), dict(intensity_unit="unknown")]:
        files.append(dict(polarity="positive", transitions=[dict(ion, **patch)]))
    window = {"batch_identity": True}
    traces, bounds = folder / "traces.json", folder / "windows.json"
    traces.write_text(json.dumps(files))
    bounds.write_text(json.dumps([window]))
    # Compare the engine bytes directly, without the terminal's trailing newline.
    output = folder / "identity.json"
    subprocess.check_call(cli_command() + [
        "peak", "table", "--traces", str(traces), "--windows", str(bounds), "--shifts", "--out", str(output)])
    native = output.read_bytes()
    wasm = page.evaluate("""async ([files, window]) => {
        const {load} = await import('./static/rust-msngrafo.js');
        return (await load('rotte')).manual_follow(files, window);
    }""", [traces.read_text(), json.dumps(window)])
    assert wasm.encode() == native, (wasm, native)
    rows = json.loads(wasm)
    assert [(r["file"], r["tr"]) for r in rows] == [
        (i, j) for i, f in enumerate(files) for j in range(len(f["transitions"]))]
    mrm, single, moved, renamed, changed, switched, *invalid = [r["identity"] for r in rows]
    assert mrm == renamed == switched == dict(channel="MRM", transition='["121>80",10,3]',
                                              polarity="+", unit="counts per second")
    assert single == moved == dict(channel="SIM", transition='["121",null,null]',
                                   polarity="+", unit="number of detector counts")
    assert changed == dict(mrm, polarity="-", transition='["121>80",11,3]')
    assert all(v is None for v in invalid), invalid


def check_noise(page, folder):
    counts = [0.1] * 7 + [11, 9, 10, 9, 11, 0, 50, 100, 50, 0]
    files = [{"name": "peak.mzML", "transitions": [{"q1": 100.1, "rt": list(range(17)), "y": counts}]}]
    traces = folder / "traces.json"
    traces.write_text(json.dumps(files))
    bounds = folder / "windows.json"
    # The second reference has mean 10 and sample SD 1. The peak is 100 over zero, so 90 over that mean.
    for noise, expected in [([0, 6], ""), ([7, 11], "90.0"), ([7, 10], "")]:
        window = dict(file=0, tr=0, a=12, b=16, baseline="zero", noise=noise)
        windows = {"columns": ["sn"], "windows": [window]}
        bounds.write_text(json.dumps(windows))
        native = subprocess.check_output(cli_command() + [
            "peak", "table", "--traces", str(traces), "--windows", str(bounds)])
        wasm = table(page, files, windows)
        assert wasm.encode() == native, (noise, wasm, native)
        row, = csv.DictReader(wasm.splitlines())
        assert row["sn_zone"] == expected, row
        assert float(row["area"]) == 12000 and float(row["height"]) == 100, row


def check_invalid_samples(page, folder):
    # Missing noise must not create S/N, nor a missing apex a smaller area.
    counts = [0.1] * 7 + [0, 50, 100, 50, 0]
    windows = {"columns": ["sn"], "windows": [
        dict(file=0, tr=0, a=7, b=11, baseline="zero", noise=[0, 6])]}
    traces, bounds = folder / "traces.json", folder / "windows.json"
    bounds.write_text(json.dumps(windows))
    for index, value in [(2, None), (9, None), (9, "100"), (2, math.nan)]:
        y = counts.copy()
        y[index] = value
        files = json.dumps([dict(transitions=[dict(q1=100.1, rt=list(range(len(y))), y=y)])])
        traces.write_text(files)
        native = subprocess.run(cli_command() + [
            "peak", "table", "--traces", str(traces), "--windows", str(bounds), "--json"],
            capture_output=True, text=True)
        assert native.returncode and "err.manint.channel" in native.stdout, native
        status, error = page.evaluate("""async body => {
            const response = await fetch("api/mantraces", {method:"POST",
                headers:{"content-type":"application/json"}, body:JSON.stringify(body)});
            return [response.status, await response.json()];
        }""", {"files": files, "windows": json.dumps(windows), "sums": False})
        assert status == 400 and error["error_key"] == "err.manint.channel", error


def check_preview(page, shifts, reference):
    page.route("http://localhost/", lambda r: r.fulfill(body="<html></html>", content_type="text/html"))
    page.route("http://localhost/plan.js", lambda r: r.fulfill(
        path=str(ROOT / "mzlab/web/integra-batch.js"), content_type="text/javascript"))
    page.goto("http://localhost/")
    plan = page.evaluate("""async shifts => {
        const {prepareBatch} = await import('/plan.js');
        const source = {fileId:'source', file:2, tr:0, channel:'SIM', transition:'180.1',
            polarity:'+', unit:'counts', revision:1};
        const target = {...source, fileId:'target', file:0};
        const blank = {...source, fileId:'blank', file:1};
        // A late worker response must never revive a cancelled preview.
        const controller = new AbortController();
        const pending = prepareBatch(source, [target, blank], controller.signal);
        const reason = new DOMException('Closed', 'AbortError');
        controller.abort(reason);
        for (const action of [() => prepareBatch(source, [target, blank], controller.signal),
                              () => pending(shifts, source, [target, blank])]) {
            try { action(); throw Error('Cancelled batch accepted'); }
            catch (e) { if (e !== reason) throw e; }
        }
        return prepareBatch(source, [target, blank])(shifts, {...source, file:0},
            [blank, {...target, file:2}]);
    }""", shifts)
    hit, empty = plan
    assert hit["fileId"] == "target" and hit["status"] == "ready" and hit["origin"] == "shifted", hit
    for key, column in (("a", "start_min"), ("b", "end_min")):
        assert math.isclose(hit[key], float(reference[column]), abs_tol=1e-9), hit
    assert empty["fileId"] == "blank" and empty["status"] == "no_peak", empty
    assert "a" not in empty and "b" not in empty, empty


def check_preview_guards(page):
    page.evaluate("""async () => {
        const {prepareBatch} = await import('/plan.js');
        const a = Object.freeze({fileId:'A', file:0, tr:2, channel:'MRM', transition:'120>80',
            polarity:'+', unit:'counts', revision:1});
        const source = {...a, fileId:'source', file:2};
        const previewBatch = (targets, replies, live) => prepareBatch(source, targets)(replies, source, live);
        const b = {...a, fileId:'B', file:1};
        const w = Object.freeze({file:0, tr:2, origin:'applied', a:1, b:2, area:99, sn:12});
        const moved = {...w, file:1, a:1.2, b:2.2, origin:'shifted'};
        const plan = previewBatch([a,b], [moved,w], [{...b,file:0}, {...a,file:1}]);
        if (!Object.isFrozen(plan) || !plan.every(Object.isFrozen) ||
            plan[0].a !== 1 || plan[1].a !== 1.2 || plan[1].origin !== 'shifted' ||
            plan.some(r => r.status !== 'ready' || 'area' in r || 'sn' in r || 'file' in r))
            throw Error('Lost identity or copied measurements');
        function check(expected, current, replies = [w], targets = [a]) {
            for (const row of previewBatch(targets, replies, current)) {
                if (row.status !== expected || 'a' in row || 'b' in row)
                    throw Error(expected + ': ' + JSON.stringify(row));
            }
        }
        for (const patch of [{polarity:'-'}, {transition:'121>80'}, {channel:'SIM'}, {unit:'mAU'}]) {
            const other = {...a, ...patch};
            check('incompatible', [other], [w], [other]);
        }
        check('invalid', [source], [w], [source]);
        const mutable = [{...a}, {...b}];
        const finish = prepareBatch(source, mutable);
        mutable.reverse();
        mutable[0].file = 0;
        mutable[1].file = 1;
        const reordered = finish([w,moved], source, mutable);
        if (reordered[0].fileId !== 'A' || reordered[0].a !== 1 || reordered[1].a !== 1.2)
            throw Error('In-place reorder changed request addresses');
        for (const changed of [null, {...source,tr:-1}, {...source,fileId:'other'}, {...source,revision:2}]) {
            if (!finish([w,moved], changed, mutable).every(r => r.status === 'stale' && !('a' in r)))
                throw Error('Stale source accepted');
        }
        // A manual source is the intended starting point. A disabled source cannot propagate.
        const manual = {...source, manual:true};
        if (prepareBatch(manual, [a])([w], manual, [a])[0].status !== 'ready')
            throw Error('Manual source rejected');
        for (const flag of ['excluded','conflict']) {
            const blocked = {...manual, [flag]:true};
            for (const [initial, live] of [[blocked,manual], [manual,blocked]]) {
                const rows = prepareBatch(initial, [a,b])([w,moved], live, [a,b]);
                if (!rows.every(r => r.status === flag && !('a' in r) && !('b' in r)))
                    throw Error('Blocked source propagated: ' + flag);
            }
        }
        // Validate live addresses too. Reindexing is safe only when each slot is unique.
        const b3 = {...b, tr:3}, collision = {...b3, file:0};
        check('ambiguous', [a,collision], [w,{...moved,tr:3}], [a,b3]);
        check('ambiguous', [a,b3], [w,{...moved,file:0,tr:3}], [a,collision]);
        check('ambiguous', [a,{...a,file:1,tr:3,transition:'other'}]);
        check('ambiguous', [a,{...source,file:1,tr:3}]);
        check('invalid', [{...a, tr:-1}]);
        check('invalid', [{...a, file:NaN}]);
        check('ambiguous', [a,{...b,file:0}]);
        check('ambiguous', [{...a,file:source.file}]);
        check('missing', []);
        check('missing', [a], []);
        for (const field of ['fileId','transition','polarity','channel'])
            check('missing', [{...a,[field]:'other'}]);
        check('stale', [{...a,revision:2}]);
        check('incompatible', [{...a,unit:'mAU'}]);
        for (const flag of ['manual','excluded','conflict']) {
            check(flag, [{...a,[flag]:true}]);
            check(flag, [a], [w], [{...a,[flag]:true}]);
        }
        check('ambiguous', [a,source,{...source,tr:3}]);
        for (const patch of [{tr:3},{transition:'other'},{unit:'mAU'},{revision:2},{excluded:true},{conflict:true}])
            check('ambiguous', [a,{...source,...patch}]);
        if (previewBatch([a], [w], [a,source])[0].status !== 'ready') throw Error('Unique source rejected');
        check('ambiguous', [a,a]);
        check('ambiguous', [a], [w,w]);
        check('ambiguous', [a,b], [w], [a,{...b,file:0}]);
        check('ambiguous', [a], [w], [a,{...a,file:1}]);
        for (const origin of ['no_peak','too_far']) check(origin, [a], [{...w,origin}]);
        for (const patch of [{a:NaN},{b:Infinity},{a:2},{a:3},{origin:'manual'}])
            check('invalid', [a], [{...w,...patch}]);
        check('invalid', [a], [w], [{...a,transition:''}]);
    }""")
    print("OK batch preview identity, protection, invalid windows and no copied measurements")


with TemporaryDirectory() as tmp:
    server = Run(port=free_port(), wd=str(Path(tmp) / "wd"))
    try:
        with sync_playwright() as pw:
            page = server.page(pw)
            shifts, reference = check_follow(page, Path(tmp))
            check_identity(page, Path(tmp))
            check_noise(page, Path(tmp))
            check_invalid_samples(page, Path(tmp))
            check_preview(page, shifts, reference)
            check_preview_guards(page)
    finally:
        server.close()
