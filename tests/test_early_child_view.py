"""The panels of a file still being indexed (tic-provvisorio.js): heights, verified MS² children, stale replies and the handoff to the index."""
from pathlib import Path
import shutil
import subprocess

import pytest


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_first_plot_heights():
    source = (Path(__file__).resolve().parents[1] / "mzlab/web/tabs.js").read_text()
    fn = source[source.index("function firstPlotHeights("):source.index("function ticSpecHeights(")]
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=fn + r"""
import assert from "node:assert/strict";
for (const n of [2,3]) {
  for (const gap of [0,6,12]) {
    for (const height of [350,570,613,720,815,1000,1300]) {
      const [c,s] = firstPlotHeights(height,gap,n===3);
      assert.ok(c>=190 && s>=190);
      const used = c+(n-1)*(s+gap);
      const expected = Math.min(330+(n-1)*(310+gap), Math.max(height,190*n+(n-1)*gap));
      assert.equal(used,expected);
    }
  }
}
""")


WEB = Path(__file__).resolve().parents[1] / "mzlab/web"
needs_node = pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")


def drive(script):
    """Runs `script` after the module, with the page functions it calls reduced to stubs."""
    src = (WEB / "tic-provvisorio.js").read_text(encoding="utf-8")
    stub = "const createXicProv = () => ({panel: () => null, wire() {}, adopt() {}, sync() {}, drop() {}, add: mz => asked.push(mz), detail: () => ''});"
    src = src.replace('import { createXicProv } from "./xic-provvisorio.js";', stub)
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=PAGE + src + script, timeout=30)


PAGE = r"""
import assert from "node:assert/strict";
const nop = () => {}, asked = [], drawn = [], closed = [];
globalThis.window = globalThis; globalThis.addEventListener = nop;
globalThis.MutationObserver = class { observe() {} disconnect() {} };
const el = () => ({classList:{toggle: nop}, style:{}, append: nop, remove: nop, setAttribute: nop, removeAttribute: nop, addEventListener: nop,
  querySelector: () => el(), querySelectorAll: () => []});
const page = {}; globalThis.document = {createElement: el, getElementById: () => null, addEventListener: (n, f) => { page[n] = f; }};
const S = {sess: null}, E = {files: [], panels: []}, UIP = {pal: 0}, PAL = ["blue"], setPal = nop, NEAR = 1e-4;
const I18N = {fix: (v, n) => (+v).toFixed(n), t: (k, v = {}) => [k, ...Object.values(v)].join(" ")};
const HR = {prof: () => ({dec: 2})}, noExt = x => x.replace(/\.raw$/, ""), fileBase = x => x.split("#")[0];
const nearIdx = (a, v) => a.reduce((b, x, i) => (Math.abs(x - v) < Math.abs(a[b] - v) ? i : b), 0);
const CONVROWS = {rows: [], rank: n => CONVROWS.rows.findIndex(r => r.name === n)}, OPENNOW = {busy: () => 1}, UPBUSY = 1;
const FILEMEM = {forget: nop, id: f => f.file}, FRAME = {next: f => f()}, pnlGap = () => 6, hostWidth = () => 640;
const syncWork = nop, fitWidth = nop, relayout = nop, fitHost = nop, apply = nop, ctl = nop, uiSave = nop, stackAfter = nop;
const draw = p => { drawn.push(p.id); }, tabFiles = t => E.files.filter(f => f.kind === t);
window.ticSpecHeights = trio => trio ? [100, 110] : [120, 140];
let near = null; const apexes = [], nearScan = async () => near, apexSpectrum = async (_, s) => { apexes.push(s.id); };      // nearScan: null as for a low-resolution file
let ids = 0;
const addPanel = (type, o) => { const p = {id: ++ids, type, el: el(), _ac: new AbortController(), ...o}; E.panels.push(p); return p; };
const closePanel = p => { closed.push(p.id); E.panels = E.panels.filter(q => q !== p); };
const tick = (ms = 0) => new Promise(r => setTimeout(r, ms));
function packet(k, fields = {}) {
  const h = {schema:"early_scan/1", n:2, k, no:k+1, rt:k+1, scans:12, level:1, polarity:1, filter:"", ...fields};
  const text = new TextEncoder().encode(JSON.stringify(h)), b = new Uint8Array(4+text.length+32);
  new DataView(b.buffer).setUint32(0,text.length,true); b.set(text,4);
  b.set(new Uint8Array(Float64Array.of(100,250,7,9).buffer),4+text.length); return b.buffer;
}
const kid = (parent, fields) => packet(parent+1, {level:2,parent,prec:250.123,parentSource:"master",...fields});
/** survey scans at 1, 3, 5... min: rows 0, 2, 4... */
const tic = (name = "a.raw", y = [1, 9, 4]) => ({name, early_tic: {rt: [1, 3, 5], y}});
const load = (...names) => { CONVROWS.rows = names.map(name => ({name})); };
const get = (path, q) => ask("api/" + path + "?" + new URLSearchParams(q));
"""


@needs_node
def test_the_page_reads_the_provisional_file():
    drive(r"""
const window_ = [90, 400], prof = {hr: true, dec: 4};
window.MZLAB_LR = {earlyScan: async (_, q) => q.rt != null ? packet(q.rt - 1, {window: window_, prof}) : kid(q.parent, {k: q.parent + 3, act: "HCD", ce: 30, nce: true})};
load("a.raw"); onIndex(tic()); await tick(20);
// the three panels of a DDA file, at the apex, on the axis of the instrument's own window
assert.deepEqual(E.panels.map(p => [p.type, p.tab, p.h]), [["chrom","pre",100],["spec","pre",110],["spec","pre",110]]);
assert.equal(pre.cur, 3); assert.equal(s2.sid, 5); assert.equal(s2.title, "dda.ms2Title 250.12"); assert.equal(sp.duo, s2.id);
assert.deepEqual(E.files.map(f => [f.file, f.kind, f._pre, f.mz_min]), [["a.raw#MS1","full",true,90],["a.raw#MS2","ms2",true,null]]);
assert.equal(E.files[0].prof1, E.files[0].prof1 && E.files[1].prof1); assert.equal(E.files[0].prof1.dec, 4);
// one scan, none between two scans, and the nearest one
const one = await get("spectrum", {k: 0, level: 1, rt0: 2.9, rt1: 3.1});
assert.deepEqual([one.mz, one.y, one.scans, one.i0, one.sid], [[100,250],[7,9],1,1,2]);
assert.equal((await get("spectrum", {k: 0, level: 1, rt0: 3.4, rt1: 3.6})).scans, 0);
assert.deepEqual(await get("nearest_scan", {k: 0, level: 1, rt: 4.4}), {rt: 5, si: 2});
const ms2 = await get("scan", {k: 1, sid: 5});
assert.deepEqual([ms2.prec, ms2.parent_no, ms2.act, ms2.ce, ms2.nce], [250.123, 3, "HCD", 30, true]);
// what only the index can say stays unanswered, and never reaches the engine
let said = false; const never = get("xicbin", {k: 0, mz: 100}); assert.ok(never instanceof Promise);
never.then(() => { said = true; }); await tick(5); assert.equal(said, false);
assert.equal(ask("api/session"), null);
// an average says that it waits; a peak asks its XIC
sp.r0 = 0.5; sp.r1 = 5.5; assert.equal(sp._waits, "");      // a click on a run with many scans a second
sp.averageWindow = [0.5, 5.5]; assert.equal(sp._waits, "load.sprov.pending 3.00"); delete sp.averageWindow;
sp.r0 = 2.9; sp.r1 = 3.1; assert.equal(sp._waits, "");
sp._a = {snap: () => ({m: 250})}; TICPROV.peak(sp, 10); assert.deepEqual(asked, [250]);
// a second survey scan brings its own product
await get("spectrum", {k: 0, level: 1, rt0: 4.9, rt1: 5.1}); await tick(5);
assert.equal(s2.sid, 7); assert.equal(E.panels.length, 3);
E.files = [{file: "a.raw#MS1", kind: "full"}]; assert.equal(get("spectrum", {k: 0}), null);
""")


@needs_node
def test_only_a_verified_child_is_shown_and_stepped():
    drive(r"""
let reply = {}, hold = null;
window.MZLAB_LR = {earlyScan: async (_, q) => {
  if (q.rt != null) return packet(q.rt - 1);
  if (hold) await new Promise(r => { hold.go = r; });
  return kid(q.parent, q.k == null ? reply : {k: q.k, ...reply});
}};
for (reply of [{level:1},{parent:1},{polarity:-1},{parentSource:"nearest"},{prec:null},{n:3},{scans:9},{k:2},{k:12},{lo:4,hi:2},{sample:2}]) {
  load("a.raw"); onIndex(tic()); await tick(5);
  assert.equal(s2, null, JSON.stringify(reply)); assert.equal(E.panels.length, 2); assert.equal(E.files.length, 1);
  drop(); assert.equal(E.panels.length, 0); assert.equal(E.files.length, 0);
}
reply = {}; onIndex(tic()); await tick(5);
assert.equal(child.h.k, 3); assert.equal(s2.auto, true);
assert.equal(await stepChild(-1), false); assert.equal(child.h.k, 3);       // the survey itself is not a product
assert.equal(await stepChild(1), true); assert.equal(s2.sid, 4); assert.equal(s2.auto, false);
// a slow answer is dropped when another survey scan is chosen meanwhile
hold = {}; const slow = stepChild(1); await tick(1); const go = hold.go; hold = null;
await get("spectrum", {k: 0, level: 1, rt0: 4.9, rt1: 5.1}); await tick(5); go();
assert.equal(await slow, false); assert.equal(s2.sid, 5);
""")


@needs_node
def test_a_late_scan_and_a_cancelled_file():
    drive(r"""
const held = {}; let apexBuf = null;
window.MZLAB_LR = {earlyTic: n => n === "m.mzML" ? {apex: apexBuf} : undefined,
  earlyScan: async (n, q) => n === "m.mzML" ? q.parent != null ? kid(q.parent) : q.rt === apexBuf?.rt ? apexBuf.buf : null : q.rt == null ? null : new Promise(r => { (held[n] ||= []).push(() => r(packet(q.rt - 1))); })};
// a slow disk: the TIC does not wait for the scan more than PATIENCE
load("a.raw", "b.raw"); onIndex(tic("a.raw")); await tick(50);
assert.equal(E.panels.length, 0);
await tick(PATIENCE); assert.equal(E.panels.length, 2); assert.equal(survey, null);
// a cancelled: b takes the place; the scan of a that arrives afterwards is not b's
CONVROWS.rows[0].state = "cancel"; onIndex(tic("b.raw", [8, 1, 1])); await tick(PATIENCE + 50);
assert.equal(shownKey, "b.raw"); assert.equal(pre.cur, 1); assert.equal(E.files[0].label, "b");
held["a.raw"].forEach(f => f()); await tick(5);
assert.equal(survey, null); assert.equal(E.panels.length, 2);
const mine = get("spectrum", {k: 0, level: 1, rt0: 0.9, rt1: 1.1}); await tick(1); held["b.raw"].forEach(f => f());
assert.equal((await mine).sid, 0); assert.equal(survey.h.k, 0);
CONVROWS.rows[1].state = "fail"; sync(); assert.equal(pre, null); assert.equal(E.panels.length, 0); assert.equal(E.files.length, 0);
// the trace first, the scan at its apex when the first pass reaches it, no other scan: the MS² of the scan shown before leaves
load("m.mzML"); onIndex(tic("m.mzML")); await tick(10);
assert.equal((await get("spectrum", {k: 0, level: 1, rt0: 2.9, rt1: 3.1})).scans, 0);
assert.equal(sp._waits, "load.sprov.pending 3.00");
apexBuf = {rt: 3, buf: packet(2)}; onIndex({name: "m.mzML"}); assert.equal(sp._waits, "");
assert.equal((await get("spectrum", {k: 0, level: 1, rt0: 2.9, rt1: 3.1})).sid, 2); await tick(5);
assert.equal(child.h.parent, 2); assert.equal(s2.sid, child.h.k);
assert.equal((await get("spectrum", {k: 0, level: 1, rt0: 0.9, rt1: 1.1})).scans, 0);
assert.equal(survey, null); assert.equal(child, null); assert.equal(s2.sid, null);
for (const t of [{rt:[1,2],y:[0,0]},{rt:[1,2],y:[NaN,Infinity]},{rt:[1,2],tic:[1]}]) assert.equal(usableTic(t), false);
assert.equal(usableTic({rt:[1,2],tic:new Float64Array([0,5])}), true);
""")


@needs_node
def test_the_open_file_takes_the_same_panels():
    drive(r"""
window.MZLAB_LR = {earlyScan: async (_, q) => q.rt != null ? packet(q.rt - 1) : kid(q.parent)};
const J = async url => new URL(url, "https://local.invalid/").searchParams.get("level") === "1" ? {si: 0, sid: 89, rt: 1} : {si: 6, sid: 91, rt: 2};
let selection; const f0 = {file: "a.raw#MS1", k: 0, kind: "full", lv: 1, rt_min: 0, rt_max: 6, ms1: 3, ms2: 9, vis: true}, f2 = {file: "a.raw#MS2", k: 1, kind: "ms2"};
window.DDA = {ms2Item: () => f2, preload: async () => {}, get: async () => ({parent: [89], idx: new Map([[91, 0]])}), selectMs2: async (p, sid, o) => { selection = [p.id, sid, o.auto]; }};
load("a.raw"); onIndex(tic()); await tick(5);
const was = [pre, sp, s2]; pre.zoom = [0.5, 4]; sp.zoom = [90, 200]; s2.h = 300;
page.keydown(); pre.cur = 1; sp.r0 = 0.9; sp.r1 = 1.1; await get("spectrum", {k: 0, level: 1, rt0: 0.9, rt1: 1.1}); await tick(5);
S.sess = {}; E.files = [f0, f2];
assert.equal(adopt("full", {...f0, file: "b.raw#MS1"}, 640, 100, 110, true), null);
const got = adopt("full", f0, 640, 200, 210, true);
assert.deepEqual([got.c, got.sp, got.s2], was);
assert.ok(was.every(p => p.tab === "full" && !p._pre)); assert.equal(got.s2.h, 300); assert.equal(got.c.h, 100);      // a resized panel keeps every height
assert.ok(got.sp._keep && got.s2._keep); assert.equal(got.sp._waits, "");
assert.equal(adopt("full", f0, 640, 200, 210, true), null);
assert.equal(spectrumAt(got.c, got.sp, f0), true); await tick(5);
assert.deepEqual(got.c.zoom, [0.5, 4]); assert.deepEqual(got.sp.zoom, [90, 200]); assert.equal(got.c.cur, 1); assert.equal(got.sp.si, 0);
assert.deepEqual(selection, [got.s2.id, 91, true]); assert.ok(!got.sp._keep && !got.s2._keep);
assert.equal(spectrumAt(got.c, got.sp, f0), false);
""")


@needs_node
def test_indexed_handoff_requires_unique_scan_and_live_selection():
    drive(r"""
const f={file:"sample", k:0}, first={schema:"early_scan/1",level:1,polarity:-1,rt:1,k:47,id:"scan=4 + test",sample:0};
const made={...first,level:2,k:48}, hand={rt:1.001,survey:first,product:made};
S.sess={}; const calls=[], selected=[];
let reply, parent=89;
const J=url=>{const q=new URL(url,"https://local.invalid/").searchParams; calls.push(q);
  return q.get("level")==="1" ? reply : {si:0,sid:90,rt:1}};
window.DDA={get:async()=>({parent:[parent],idx:new Map([[90,0]])}),selectMs2:(_,sid,opts)=>{assert.equal(opts.auto,!made.manual); selected.push(sid);}};
function trio(){
  const c={id:1,cur:hand.rt}, s={id:2,link:1,duo:3,k:0,level:1,r0:0,r1:2,zoom:[4,8]}, p={id:3,dda:2};
  E.files=[f]; E.panels=[c,s,p]; S.sess={}; return [c,s,p];
}
const hit={si:0,sid:89,rt:1}; reply=hit;
let [c,s,p]=trio();
await resolveSurvey(c,s,p,f,hand);
assert.equal(calls[0].get("native"),first.id); assert.equal(calls[0].get("sample"),"0");
assert.equal(calls[0].get("exact"),"1"); assert.equal(calls[0].get("polarity"),"-1");
assert.equal(calls[0].get("rt"),"1"); assert.equal(calls[0].has("scank"),false);
assert.equal(s.si,0); assert.equal(c.cur,1); assert.deepEqual(s.zoom,[4,8]);
assert.deepEqual(selected,[90]);
made.manual=true; [c,s,p]=trio(); await resolveSurvey(c,s,p,f,hand);
assert.equal(selected.pop(),90); calls.length=2;
window.MZLAB_LR={files:new Map([["sample",{nat:true}]])};
parent=88; [c,s,p]=trio(); await resolveSurvey(c,s,p,f,hand);
assert.equal(calls[2].get("scank"),"47"); assert.equal(calls[2].has("native"),false);
assert.deepEqual(selected,[90]);
for (const miss of [{rt:1},{si:null,sid:null,rt:null},{si:2,sid:42,rt:4},null]) {
  [c,s,p]=trio(); reply=miss; await resolveSurvey(c,s,p,f,hand);
  assert.equal(s.si,undefined); assert.equal(c.cur,hand.rt);
}
for (const change of [()=>c.cur=2,()=>s.si=5,()=>s.r1=4,()=>E.files=[{...f}],()=>S.sess={},()=>E.panels=[],()=>s.filt="new"]) {
  [c,s,p]=trio(); let release; reply=new Promise(r=>release=r);
  const pending=resolveSurvey(c,s,p,f,hand); change(); release(hit); await pending;
  assert.notEqual(s.si,0); assert.equal(s.r0,0);
}
parent=89; [c,s,p]=trio(); reply=hit; p.sid=5;      // the MS2 chosen by hand while the scans are looked for stays
const byHand=resolveSurvey(c,s,p,f,hand); p.sid=73; await byHand; assert.deepEqual(selected,[90]);
// a reader that names no survey scan: the exact scan of the time shown, not a window around it
const bare={rt:1.001}; near={rt:1.00104}; [c,s,p]=trio(); await resolveSurvey(c,s,p,f,bare);
assert.deepEqual([s.r0,s.r1,c.cur],[near.rt-NEAR,near.rt+NEAR,near.rt]); assert.deepEqual(apexes,[]);
// the early apex was a scan of the lock mass, which the sample does not have: the apex of the chart, unless the user chose the time
near={rt:4}; [c,s,p]=trio(); await resolveSurvey(c,s,p,f,bare); assert.deepEqual(apexes,[2]); assert.equal(s.r0,0);
[c,s,p]=trio(); await resolveSurvey(c,s,p,f,{...bare,moved:true}); assert.deepEqual(apexes,[2]); assert.equal(c.cur,4);
""")
