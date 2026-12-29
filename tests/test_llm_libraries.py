"""The libraries of the assistant (flow/lazy/flow-llm-libraries.js on LIB.offer and LIB.take of mzlab/web/libreria-prendi.js) in node, with a stub worker, a stub app and invented packages:
no MS2 = no request for a package, a stopped or failed download names nothing as installed, the site and the app give the same answer, a file of the user is never replaced."""
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "mzlab" / "web"
pytestmark = pytest.mark.skipif(not shutil.which("node") and not os.environ.get("GITHUB_ACTIONS"), reason="node not available")

STUB = r"""
import { readFileSync } from "node:fs";
const G = globalThis;
const pk = (id, polarity, more) => ({ id, name: "Library " + id, polarity, size: 9e6, spectra: 70, license: "CC0", description: "Invented " + id, transport: { format: "mzlt/1", size: 3e6 }, ...more });
const CAT = { libraries: [pk("a-pos", 1), pk("a-neg", -1), pk("odd-pos", 1, { optional: true, caution: "wrong_names" })] };
G.window = G; G.dispatchEvent = () => {}; G.Event = class { constructor(t) { this.type = t; } };
G.DDA = { ms2Item: f => ({ ms2: f.n }) };
G.S = { opening: false };
/** one page: `files` = [polarity, MS2 scans], `app` = the native side; `state` of each package, `calls` = what reached the worker and the app */
function page({ files, app = false, state = {}, offline = false, fail = null, hold = false, hist = [] }) {
  const calls = [], st = { ...state }, own = { id: "f:my lab.mzlib", name: "my lab", size: 1e6 };
  G.E = { files: files.map(([polarity, n], k) => ({ k, file: k + ".mzML", polarity, n })) };
  let free = () => {};
  const engine = async (ids, show) => {
    const done = [], failed = [];
    for (const id of ids) {
      show({ id, bytes: 1, total: 3 });
      if (hold) { await new Promise(r => { free = r; }); failed.push({ id, key: "lib.dl.err.cancelled", params: {} }); break; }
      if (fail === id) { failed.push({ id, key: "lib.dl.err.hash", params: { detail: "piece", what: "piece" } }); continue; }
      st[id] = "installed"; done.push(id);
    }
    return { done, failed };
  };
  const call = async (cmd, p = {}, show = () => {}) => {
    calls.push(cmd);
    if (cmd === "catalog") { if (offline) throw Object.assign(new Error("offline"), { key: "lib.dl.err.offline", params: { detail: "x" } }); return { cat: CAT, avail: CAT.libraries.map(l => ({ id: l.id, stato: st[l.id] || "new" })) }; }
    if (cmd === "pick") { const c = JSON.parse(p.counts), pos = c.pos > 0, neg = c.neg > 0, none = !pos && !neg;
      return { text: JSON.stringify({ reason: !c.files ? "no_file" : none ? "no_ms2" : pos && neg ? "mixed" : pos ? "positive_only" : "negative_only", packages: CAT.libraries.filter(l => !l.optional && (none || (l.polarity > 0 ? pos : neg))) }) }; }
    if (cmd === "list") return { libs: [own, ...CAT.libraries.filter(l => st[l.id] === "installed").map(l => ({ id: "f:" + l.id + ".mzlib", name: l.id, catalogName: l.name, size: l.size, versione: "1" }))] };
    if (cmd === "cancel") { free(); return {}; }
    if (cmd === "download") return engine(p.ids, show);
    throw new Error(cmd);
  };
  let heard = () => {};
  const T = app ? { invoke: async (cmd, a) => { calls.push(cmd);
    if (cmd === "lib_catalog") return JSON.stringify(offline ? { status: "error", error_key: "lib.dl.err.offline", detail: "x" } : { status: "ok", catalog: CAT });
    if (cmd === "lib_cancel") return free();
    const r = await engine(a.ids, p => heard({ payload: p })); return JSON.stringify({ status: "ok", done: r.done, failed: r.failed.map(f => ({ id: f.id, error_key: f.key, detail: f.params.detail || "" })) }); } } : null;
  G.__TAURI__ = app ? { event: { listen: async (_, f) => { heard = f; return () => { heard = () => {}; }; } } } : undefined;
  G.LIB = { offer: () => offer({ call, T }), take: (ids, o) => take(ids, { ...o, call, T }), counts: countsOf };
  const cards = [], said = [], text = n => typeof n === "string" ? n : (n.text || "") + n.kids.map(text).join("|"), focus = {};
  const el = (tag, a = {}, ...kids) => { const n = { tag, ...a, kids, style: {}, contains: () => false, remove() { this.gone = true; }, focus() {}, get textContent() { return this.text || ""; }, set textContent(v) { this.text = v; said.push(v); } }; return n; };
  G.document = { activeElement: null };
  const match = { id: "m", step: "spectra.match@1", in: {} };
  const S = { plan: { steps: [match, { id: "x", step: "features.align@1" }] }, reg: { byId: new Map([["spectra.match", {}], ["features.align", {}]]) }, history: hist, refresh() { hist.push(1); } };
  Object.assign(G.FLOW, { el, btn: (_, label, run, t) => el("button", { label, run, text: t }), instanceOf: (p, id) => p.steps.find(s => s.id === id), validate: () => [], message: p => p.key,
    installedSet: async (_, inst, __, pol) => { const libs = CAT.libraries.filter(l => st[l.id] === "installed" && (l.polarity > 0) === (pol === "pos")).map(l => ({ name: l.id + ".mzlib", version: "1" })); inst.in.library = libs.map(l => "file:" + l.name); return { none: !libs.length, libraries: libs }; } });
  let halt = false; const edited = [];
  const tools = G.FLOW.llmLibraries({ S, put: c => cards.push(c), stopped: () => halt, edited: l => edited.push(l) });
  return { tools, calls, cards, said, text, match, edited, stop: () => { halt = true; } };
}
G.FLOW = {}; G.I18N = { t: (k, p) => k + (p && p.what ? ":" + p.what : "") };
new Function(readFileSync(process.env.LIBTOOLS, "utf-8")).call(G);
const DDA = [["positive", 40]];
"""


def run(body):
    pick = (WEB / "libreria-pick.js").read_text(encoding="utf-8")
    take = (WEB / "libreria-prendi.js").read_text(encoding="utf-8").replace('import { planOf } from "./libreria-pick.js";', "")
    p = subprocess.run(["node", "--input-type=module", "-e", pick + take + STUB + body], capture_output=True, encoding="utf-8", timeout=60,
                       env={**os.environ, "LIBTOOLS": str(ROOT / "flow" / "lazy" / "flow-llm-libraries.js")})
    assert p.returncode == 0, p.stderr[-2000:]
    return json.loads(p.stdout)


def test_the_list_says_what_fits_with_size_licence_and_caution():
    o = run("const p = page({ files: DDA }); console.log(JSON.stringify([await p.tools.library_list({}), p.calls, [...FLOW.llmLibraryNames]]));")
    (r, calls, names), c = o, o[0]["content"]
    assert r["ok"] and c["ms2_scans"] == {"pos": 40, "neg": 0, "unknown": 0} and "no_ms2" not in c
    assert c["recommended"] == [{"id": "a-pos", "name": "Library a-pos", "ion_mode": "pos", "download_mb": 3, "state": "new", "spectra": 70, "description": "Invented a-pos", "license": "CC0"}]
    assert [x["id"] for x in c["others"]] == ["a-neg", "odd-pos"] and "wrong" in c["others"][1]["caution"]
    assert c["installed"] == [{"name": "my lab", "size_mb": 1, "own_file": True}] and names == ["my lab"], "a name the user gave can be hidden"
    assert "download" not in calls


@pytest.mark.parametrize("files, seen", [("[['positive', 0]]", 1), ("[]", 0)])
def test_without_ms2_nothing_is_downloaded(files, seen):
    r, listed, calls, cards = run(f"const p = page({{ files: {files} }}); console.log(JSON.stringify([await p.tools.library_download({{ ids: ['a-pos'] }}), await p.tools.library_list({{}}), p.calls, p.cards.length]));")
    assert not r["ok"] and r["content"] == {"error_key": "err.llm.lib.ms2", "params": {"files": seen}}
    assert listed["content"]["recommended"] == [] and listed["content"]["no_ms2"]
    assert "download" not in calls and cards == 0


SAME = """const out = [];
for (const app of [false, true]) {
  const p = page({ files: DDA, app }), got = await p.tools.library_download({}), again = await p.tools.library_download({}), used = await p.tools.library_use({ instance: "m" });
  out.push([got, again, used, p.cards.map(p.text), p.said, p.match.in, p.edited, (await p.tools.library_list({})).content]);
}
console.log(JSON.stringify(out));"""


def test_site_and_app_download_the_pick_and_the_step_searches_it():
    site, app = run(SAME)
    assert site == app
    got, again, used, cards, said, wired, edited, listed = site
    assert got["content"] == {"downloaded": ["a-pos"], "already_installed": []} and again["content"] == {"downloaded": [], "already_installed": ["a-pos"]}
    assert len(cards) == 1 and "3 MB" in cards[0] and "CC0" in cards[0] and said[-1] == "Installed: Library a-pos.", (cards, said)
    assert used["content"]["libraries"] == [{"name": "a-pos.mzlib", "version": "1"}] and used["content"]["ion_mode"] == "pos"
    assert wired == {"library": ["file:a-pos.mzlib"]} and edited == ["Libraries of m"]
    assert listed["recommended"][0]["state"] == "installed"


STOP = """const out = [];
for (const app of [false, true]) for (const how of ["button", "assistant"]) {
  const p = page({ files: DDA, app, hold: true }), wait = p.tools.library_download({});
  while (!p.cards.length || !p.said.length) await new Promise(r => setTimeout(r, 5));
  if (how === "button") p.cards[0].kids.find(k => k.tag === "button").run(); else p.stop();
  const r = await wait; out.push([r, p.said.at(-1), (await p.tools.library_list({})).content.recommended[0]?.state, p.cards[0].kids.filter(k => k.gone).map(k => k.tag)]);
}
console.log(JSON.stringify(out));"""


def test_a_stopped_download_installs_nothing():
    for r, said, state, gone in run(STOP):
        assert not r["ok"] and r["content"]["error_key"] == "err.llm.lib.download" and r["content"]["params"]["downloaded"] == []
        assert said.startswith("No library was installed.") and "cancelled" in said and state == "new" and gone == ["progress", "button"]


def test_a_failure_and_a_missing_connection_say_why():
    bad, off, off_list = run("""console.log(JSON.stringify([await (page({ files: [["positive", 4], ["negative", 4]], fail: "a-neg" })).tools.library_download({}), await (page({ files: DDA, offline: true })).tools.library_download({}), (await (page({ files: DDA, offline: true })).tools.library_list({})).content]));""")
    assert not bad["ok"] and bad["content"]["params"]["downloaded"] == ["a-pos"] and "Library a-neg: lib.dl.err.hash" in bad["content"]["params"]["why"]
    assert off["content"]["params"]["why"] == off_list["no_catalog"] == "lib.dl.err.offline"
    assert off_list["installed"] and off_list["recommended"] == []


def test_a_file_of_the_user_is_not_replaced_and_wrong_arguments_are_named():
    own, wrong, step, both, none = run("""const two = [["positive", 4], ["negative", 4]], out = [];
out.push(await page({ files: DDA, state: { "a-pos": "local" } }).tools.library_download({}));
out.push(await page({ files: DDA }).tools.library_download({ ids: ["nope"] }));
out.push(await page({ files: DDA }).tools.library_use({ instance: "x" }));
out.push(await page({ files: two }).tools.library_use({ instance: "m" }));
out.push(await page({ files: DDA }).tools.library_use({ instance: "m" }));
console.log(JSON.stringify(out));""")
    assert own["content"] == {"error_key": "err.llm.lib.own", "params": {"id": "a-pos"}}
    assert wrong["content"]["params"] == {"field": "ids", "unknown": ["nope"]}
    assert step["content"]["params"] == {"field": "instance", "instances": ["m"]}
    assert both["content"]["params"]["field"] == "ion_mode"
    assert none["content"] == {"error_key": "err.llm.lib.none", "params": {"ion_mode": "pos"}}


def test_two_downloads_take_turns():
    order = run("""const log = []; const a = turn(async () => { log.push("a"); await new Promise(r => setTimeout(r, 20)); log.push("a end"); throw new Error("x"); }).catch(() => {}); const b = turn(async () => { log.push("b"); });
await a; await b; console.log(JSON.stringify(log));""")
    assert order == ["a", "a end", "b"]
