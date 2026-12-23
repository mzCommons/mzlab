"""Exercise the optional Flow report registry, evidence and isolation on synthetic inputs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright

# In package order, not request order. This is the public set, not a second requirements registry.
IDS = "blank quality occurrence paired coverage emerging mixtures fingerprint campaigns follow_up libraries agreement".split()


def cases():
    empty = dict(schema="flow-report-input/1", reports={})
    yield empty
    uid = hashlib.sha256(b"file_uid/1\x00one\x00physical").hexdigest()[:20]
    sample = dict(file="one", sha256="", injection_order=1, kind="sample", time_unit="min", time_confirmed=False,
                  series="", replicate=1, istd=False, note="", compound="", sample_id="physical", extra={"aliquot": "x"})
    table = dict(schema="attrib/1", files=[dict(file="one", file_uid=uid)],
                 rows=[dict(id=7, row_uid="r", level=None, evidence="proof")],
                 measures=[dict(id=7, cells=[dict(state="detected", area=0)])])
    selected = {key: {} for key in reversed(IDS)}
    full = dict(empty, reports=selected, samples=dict(schema="samples/1", samples=[sample]),
                provenance=dict(schema="prov/1", plan_sha256="test"), attrib=table)
    yield full
    yield dict(full, reports=dict(selected, libraries={"sources": {"library_before": ""}}))
    yield dict(full, reports={"follow_up": {}})
    yield full


def analytical_case():
    request = list(cases())[1]
    table = request["attrib"]
    table["rows"][0]["level"] = "L1"
    samples = request["samples"]["samples"]
    samples[0].update(batch="b", matrix="water", extra=dict(method="m", instrument="i"))
    for order, kind in enumerate(("blank", "qc", "qc"), 2):
        name = f"file-{order}"
        uid = hashlib.sha256(f"file_uid/1\0{name}\0{kind}".encode()).hexdigest()[:20]
        samples.append(dict(samples[0], kind=kind, sample_id=kind, file=name, injection_order=order))
        table["files"].append(dict(file=name, file_uid=uid))
        table["measures"][0]["cells"].append(dict(state="detected", area=order))
    sample = table["files"][0]["file_uid"]
    table["measures"][0]["cells"][0]["area"] = 20
    q = dict(method_version="v", unit="ng/L", limit_source="lab", approved=True, kind="calibrated",
             validity="valid", censor="none", value=5, lod=1, loq=2, cal_min=2, cal_max=20, dilution=1)
    threshold = dict(version="r1", unit="ng/L", value=10, rule=dict(kind="absolute", uncertainty=1))
    coverage = dict(sources=dict(threshold="ref"), thresholds=dict(r=dict(v=dict(water=threshold))))
    request.update(quantities={"r": {sample: q}}, reports=dict(blank={}, quality={}, coverage=coverage))
    return request


def verify_payloads(result):
    nodes = {n["id"]: n["payload"] for n in json.loads(result)["nodes"]}
    assert nodes["blank"]["rows"] and nodes["quality"]["series"]
    assert any(row["decision"] == "below" for row in nodes["coverage"]["grid"])


def native(cli, folder, data):
    (folder / "input.json").write_bytes(data.encode())
    outputs = []
    for threads in ("1", "4"):
        name = f"result-{threads}.json"
        subprocess.run([cli, "flow", "report", "--inputs", "input.json", "--out", name], cwd=folder,
                       env=dict(os.environ, RAYON_NUM_THREADS=threads), check=True, timeout=30)
        outputs.append((folder / name).read_bytes())
    assert outputs[0] == outputs[1], "CLI output depends on worker count"
    rpc = dict(jsonrpc="2.0", id=1, method="tools/call",
               params=dict(name="flow_report", arguments=dict(args=["input.json"], flags=dict(inputs=True))))
    reply = subprocess.check_output([cli, "mcp", "--root", str(folder), "--share", "tables"],
                                    input=(json.dumps(rpc) + "\n").encode(), cwd=folder, timeout=30)
    assert json.loads(reply)["result"]["content"][0]["text"].encode() == outputs[0], "MCP differs from CLI"
    return outputs[0].decode()


def verify(results):
    registry, full, broken, subset, restored = map(json.loads, results)
    assert registry["schema"] == "flow-reports/1" and registry["nodes"] == [] and "inputs" not in registry
    assert sorted(r["id"] for r in registry["registry"]) == sorted(IDS)
    nodes = {r["id"]: r for r in full["nodes"]}
    assert len(full["nodes"]) == len(nodes) == len(IDS) and set(nodes) == set(IDS)
    assert nodes["follow_up"]["status"] == "ready"
    assert nodes["blank"]["status"] == "partial"
    assert nodes["libraries"]["status"] == "unavailable"
    assert "blank" in nodes["blank"]["missing"]
    sample, = full["inputs"]["files"]
    assert sample["sample"] == "physical" and sample["aliquot"] == "x"
    row, = full["inputs"]["rows"]
    assert row["evidence"] == "proof" and row["cells"][0]["area"] == 0
    assert row["cells"][0]["file_uid"] == sample["file_uid"]
    assert broken["inputs"] == full["inputs"]
    assert [n["id"] for n in broken["nodes"] if n["status"] == "failed"] == ["libraries"]
    assert [n for n in broken["nodes"] if n["id"] != "libraries"] == [
        n for n in full["nodes"] if n["id"] != "libraries"]
    assert subset["nodes"] == [nodes["follow_up"]]
    assert restored == full and results[-1] == results[1]


WORKER = """
import init, {ReportSession} from 'https://flow.invalid/mzlab_feat_wasm.js';
self.onmessage = async ({data}) => {
    try { await init(); await load(); } catch (error) { postMessage({error:String(error)}); return; }
    const session = new ReportSession();
    try {
        postMessage(data.map(request => enrich(session.run(new TextEncoder().encode(request)))));
    } catch (error) { postMessage({error:String(error)}); } finally { session.free(); }
};
"""
RUN = """
async ([source, requests, count]) => {
    const url = URL.createObjectURL(new Blob([source], {type:'text/javascript'}));
    const workers = Array.from({length:count}, () => new Worker(url, {type:'module'}));
    try {
        return await Promise.all(workers.map(w => new Promise((resolve, reject) => {
            const timer = setTimeout(() => reject(Error('report worker timeout')), 30000);
            w.onmessage = e => { clearTimeout(timer); e.data.error ? reject(Error(e.data.error)) : resolve(e.data); };
            w.onerror = e => { clearTimeout(timer); reject(Error(e.message)); };
            w.postMessage(requests);
        })));
    } finally {
        workers.forEach(w => w.terminate());
        URL.revokeObjectURL(url);
    }
}
"""


def browser(wasm, chromium, requests, expected, engines):
    assets = {f"https://flow.invalid/{name}": wasm / name for name in ("mzlab_feat_wasm.js", "mzlab_feat_wasm_bg.wasm")}

    bridge = "const load = () => {}, enrich = doc => doc;"
    if engines:
        for asset in ("mzlab_feat_wasm.js", "mzlab_feat_wasm_bg.wasm"):
            assets[f"https://flow.invalid/engines/{asset}"] = engines / asset
        bridge = "import load, {flow_report_payloads as enrich} from 'https://flow.invalid/engines/mzlab_feat_wasm.js';"
    worker = bridge + WORKER

    def serve(route):
        url = route.request.url
        if url in assets:
            route.fulfill(path=assets[url])
        elif url == "https://flow.invalid/":
            route.fulfill(body="<html></html>", content_type="text/html")
        else:
            route.abort()

    with sync_playwright() as pw:
        app = pw.chromium.launch(executable_path=chromium)
        page = app.new_page()
        page.route("**/*", serve)
        page.goto("https://flow.invalid/")
        for count in (1, 4):
            results = page.evaluate(RUN, [worker, requests, count])
            assert results == [expected] * count, f"browser differs from CLI with {count} workers"
        app.close()


LIST = """
async ([report, id]) => {
    const engines = await import('https://flow.invalid/engines/mzlab_feat_wasm.js');
    await engines.default();
    const plan = JSON.parse(report).nodes.find(n => n.id === 'follow_up').payload;
    // the document as the CLI saves it, and the payload as the page sends it
    return [report, JSON.stringify(plan)].map(text => engines.flow_follow_inclusion(text, id));
}
"""


def follow_list(cli, engines, chromium):
    """The inclusion list of a reviewed MS2 action: the bytes of the CLI and of the browser module."""
    report = Path(__file__).resolve().parents[1] / "tests/data/flow_reports/follow_result.json"
    with TemporaryDirectory() as tmp:
        saved = Path(tmp) / "msms.csv"
        subprocess.run([cli, "flow", "report", report, "--inclusion", "msms", "--out", saved], check=True, timeout=30)
        want = saved.read_bytes().decode()

    def serve(route):
        name = route.request.url.rsplit("/", 1)[-1]
        if name:
            route.fulfill(path=engines / name)
        else:
            route.fulfill(body="<html></html>", content_type="text/html")

    with sync_playwright() as pw:
        app = pw.chromium.launch(executable_path=chromium)
        page = app.new_page()
        page.route("**/*", serve)
        page.goto("https://flow.invalid/")
        lists = page.evaluate(LIST, [report.read_text(encoding="utf-8"), "msms"])
        app.close()
    assert want.count("\n") >= 2 and lists == [want] * 2, "inclusion list: browser differs from CLI"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--flowtab", type=Path, required=True)
    parser.add_argument("--chromium", help="optional browser executable")
    parser.add_argument("--flowreports", type=Path, help="also verify the optional engine module")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run without Python optimization to enable assertions")
    requests = [json.dumps(case) for case in cases()]
    if args.flowreports:
        requests.append(json.dumps(analytical_case()))
    with TemporaryDirectory() as tmp:
        expected = [native(args.cli.resolve(), Path(tmp), data) for data in requests]
    verify(expected[:5])
    if args.flowreports:
        verify_payloads(expected[-1])
    browser(args.flowtab.resolve(), args.chromium, requests, expected, args.flowreports)
    if args.flowreports:
        follow_list(args.cli.resolve(), args.flowreports.resolve(), args.chromium)
    print(f"Flow reports: 12 nodes, {len(requests)} requests, CLI = MCP = Chromium (1 and 4 workers)")


if __name__ == "__main__":
    main()
