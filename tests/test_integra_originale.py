"""Automatic peak history uses only completed engine records and JSON session state."""
from pathlib import Path
import subprocess

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"
SETUP = r"""
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
globalThis.window = {};
const mod = await import("data:text/javascript;base64," + readFileSync("integra-originale.js").toString("base64"));
const {captureAuto, originalOf, commitEdit, protectedPeak, recalculate, restoreAuto, exclusion, isExcluded} = mod;
assert.equal(window.INTORIGINAL.restoreAuto, restoreAuto);
const picchi = readFileSync("picchi.js", "utf8");
const clash = runInNewContext(picchi.slice(picchi.indexOf("const INT_EPS"), picchi.indexOf("function nearMsg")) + "\nintClash");
const source = "synthetic-hash", reopen = value => JSON.parse(JSON.stringify(value));
const base = {id: 8, k: 0, key: "m|0|tx", ion: "ion", name: "trace", file: "s1", time: null,
  panel: "P", a: 2.013, b: 3.004, area: -312.3460900012345, below: 400, clamped: 0, height: 45, rt: 2.4, corr: ""};
const line = {bm: "line", bl: [base.a, 1, base.b, 5], snap: {a: "man", b: "man"}, my: {a: 1, b: 5}};
const samples = {
  files: {...base, ...line, org: "unmatched", grp: 2.41, sn: null},
  lr: {...base, ...line, auto: {half: 3, half_auto: true, valley: 0.4, sn_min: 4, split: "drop",
    baseline: "line", noise: 2, sn: 8, end0: 1, end1: 5, b0: 1, b1: 5,
    clamp0: "none", clamp1: "none", area: base.area, below: 400, area_zero: 351}},
  click: {...base, bm: "edges", click: {apex: 2.4, points: 6, area: 150, noise: 1, sn: 3,
    forced: true, refused: ["sn"], params: {min_sn: 4}}},
  hr: {...base, key: "x|0|5", bm: "edges", base: [base.a, 5, base.b, 1]}
};
const metadata = {engine: "test-v1", method: {width: 3}, indices: [1, 7], search: [1, 5],
  noise: {method: "rms", region: [0.1, 0.5]}, unit: "counts x s"};
const init = route => captureAuto(structuredClone(samples[route]), route, source, metadata);
const edit = it => commitEdit(it, {...it, a: 2.2, area: -13.1, below: 42, splits: [2.4],
  bm: "line", bl: [2.2, 42, 3.004, 43], lvl: true, st: 55}, source, {author: "A", reason: "test"});
"""


def check(body):
    subprocess.run(["node", "--input-type=module", "-e", SETUP + body], cwd=WEB, check=True)


def test_restores_all_record_types_after_two_edits_and_reopen():
    check(r"""
for (const [route, fixture] of Object.entries(samples)) {
  const prior = init(route);
  const it = reopen(edit(edit(prior)));
  assert.ok(protectedPeak(it, source));
  assert.equal(it.auto, undefined);
  assert.equal(it.org, fixture.org);
  assert.equal(it.grp, fixture.grp);
  assert.deepEqual(originalOf(it, source), fixture);
  const p = {ints: [it], noise: {ion: [1, 2]}};
  const before = JSON.stringify(p);
  const {record} = restoreAuto(p, it, source, clash);
  assert.equal(JSON.stringify(p), before);
  const {peakHistory, ...restored} = record;
  assert.deepEqual(restored, fixture);
  assert.deepEqual(peakHistory.revisions.map(e => e.action), ["auto", "manual", "manual", "restore"]);
  assert.deepEqual(peakHistory.metadata, metadata);
  assert.equal(peakHistory.revisions[1].details.reason, "test");
  assert.deepEqual(peakHistory.revisions[1].result.splits, [2.4]);
  assert.ok(!Object.hasOwn(peakHistory.revisions[1].result, "peakHistory"));
  const after = JSON.stringify({...p, ints: [record]});
  assert.deepEqual(JSON.parse(before).ints[0], it);
  assert.deepEqual(JSON.parse(after).ints[0], record);
  if (record.bl) record.bl[1] = 90;
  assert.deepEqual(originalOf(record, source), fixture);
  assert.throws(() => { originalOf(record, source).a = 9; }, TypeError);
}
const it = init("lr");
it.auto.area = 1;
metadata.method.width = 42;
assert.equal(originalOf(it, source).auto.area, base.area);
assert.equal(it.peakHistory.metadata.method.width, 3);
assert.throws(() => { originalOf(it, source).my.a = 1; }, TypeError);
""")


def test_incomplete_or_lossy_data_and_trace_arrays_are_never_saved():
    check(r"""
const cycle = {}; cycle.loop = cycle;
for (const invalid of [Infinity, NaN, -0, undefined, [,1], 3n, new Date(), new Float32Array(2), cycle, {x: [1,2]}]) {
  assert.throws(() => captureAuto(samples.lr, "lr", source, {value: invalid}), TypeError);
  assert.throws(() => captureAuto({...samples.lr, extra: invalid}, "lr", source), TypeError);
}
assert.throws(() => captureAuto({...samples.lr, wait: true}, "lr", source));
assert.throws(() => captureAuto({...samples.lr, area: NaN}, "lr", source));
assert.throws(() => captureAuto(init("lr"), "lr", source));
assert.throws(() => captureAuto(samples.lr, "lr", ""));
const it = init("lr");
assert.throws(() => commitEdit(it, {...it, below: Infinity}, source));
assert.throws(() => commitEdit(it, {...it, key: "m|0|other"}, source));
assert.throws(() => commitEdit(it, it, "changed"));
""")


def test_legacy_evidence_and_manual_windows_have_no_original():
    check(r"""
for (const raw of [samples.lr, samples.click, {...base, zero: true}]) {
  const it = reopen(edit(raw));
  assert.equal(originalOf(it, source), null);
  assert.equal(restoreAuto({ints: [it]}, it, source, clash).status, "unavailable");
  assert.ok(protectedPeak(it, source));
  assert.deepEqual(it.peakHistory.legacy, raw);
}
assert.throws(() => captureAuto({...base, zero: true}, "hr", source));
""")


def test_forced_peaks_and_uncommitted_anchor_edits_are_protected():
    check(r"""
const x = init("lr"); x.my.a = 31;
const gate = {...samples.lr, gate: {state: "forced", checks: [{pass: false}]}};
for (const it of [x, edit(init("lr")), init("click"), captureAuto(gate, "lr", source)]) {
  assert.equal(recalculate({ints: [it]}, it, [samples.lr], source, clash).status, "protected");
}
assert.equal(protectedPeak(init("files"), source), false);
""")


def test_manual_noise_region_protects_a_peak_after_reopen():
    check(r"""
const it = init("lr"), next = {...samples.lr, area: 74};
const apply = peak => recalculate({ints: [peak]}, peak, [next], source, clash);
const zone = {z: [0.2, 0.6], scope: "file"};
it.nz = zone;
for (const peak of [it, reopen(it)]) {
  assert.equal(apply(peak).status, "protected");
  assert.deepEqual(peak.nz, zone);
  assert.deepEqual(originalOf(peak, source), samples.lr);
}
delete it.nz;
assert.equal(apply(reopen(it)).status, "ok");
""")


def test_restore_checks_source_handles_and_neighbor_constraints():
    check(r"""
const it = edit(init("lr")), neighbor = {...base, id: 44, a: 1, b: 2.1};
const restore = (...others) => restoreAuto({ints: [it, ...others]}, it, source, clash);
assert.equal(restore(neighbor).status, "clash");
assert.equal(restore({...neighbor, b: base.a}).status, "ok");
assert.equal(restore({...neighbor, key: "m|0|ty"}, {...neighbor, key: "m|1|tx", k: 1}).status, "ok");
assert.equal(restoreAuto({ints: [reopen(it)]}, it, source, clash).status, "stale");
assert.equal(restoreAuto({ints: [it]}, it, "changed", clash).status, "unavailable");
assert.equal(originalOf({...it, fol: true}, source), null);
assert.equal(originalOf({...it, k: 1}, source), null);
assert.equal(originalOf({...it, ion: "another"}, source), null);
const corrupt = reopen(it);
corrupt.peakHistory.original.area = null;
assert.equal(originalOf(corrupt, source), null);
it.nm = "New name"; it.fn = {"m|1|tx": "Alternative"};
assert.equal(restore().record.nm, it.nm);
assert.deepEqual(restore().record.fn, it.fn);
""")


def test_recalculation_requires_one_match_and_retains_initial_result():
    check(r"""
const it = init("lr"), p = {ints: [it]}, next = {...samples.lr, id: 27, b: 3.2, area: 74};
const apply = (...matches) => recalculate(p, it, matches, source, clash, {engine: "test-v2"});
assert.equal(apply().status, "missing");
assert.equal(apply(next, next).status, "ambiguous");
assert.equal(apply({...next, key: "m|0|ty"}).status, "review");
assert.equal(apply({...next, area: NaN}).status, "review");
const x = reopen(apply(next).record);
assert.equal(x.id, it.id);
assert.equal(x.area, 74);
assert.equal(x.peakHistory.revisions.at(-1).details.engine, "test-v2");
assert.equal(x.peakHistory.metadata.engine, "test-v1");
assert.equal(protectedPeak(x, source), false);
assert.deepEqual(originalOf(x, source), samples.lr);
assert.equal(restoreAuto({ints: [x]}, x, source, clash).record.area, base.area);
""")


def test_exclusion_covers_original_and_edited_windows_only_on_matching_trace():
    check(r"""
const it = init("lr"), moved = commitEdit(it, {...it, a: 5, b: 6}, source);
const p = reopen({ints: [], intExclusions: [exclusion(moved, source)]});
assert.ok(isExcluded(p, it, source, clash));
assert.ok(isExcluded(p, moved, source, clash));
assert.ok(!isExcluded(p, {...it, key: "m|0|ty"}, source, clash));
assert.ok(!isExcluded(p, it, "another", clash));
assert.equal(recalculate({...p, ints: [it]}, it, [samples.lr], source, clash).status, "excluded");
""")


LR_SETUP = r"""
const {run} = await import("./integra-tutti.js");
const hash = "b".repeat(64), file = {sha256: hash, label: "sample", file: "s.mzML", time: null};
const trace = {k: 0, key: "m|0|tx", name: "trace", ion: "tx", x: [1,2.1,2.3,3,4], y: [3,0,4,0,1]};
const p = {type: "mrm", k: 0, title: "Test", ints: [], _a: {sr: [trace], x0: 1.5, x1: 3.5}};
const reply = {params: {half: 2, half_auto: true, valley: 0.1, split: "drop", sn: 5, noise: 2, baseline: "engine"},
  definitions: {sn: "whole trace"}, peaks: [{lo: 1, hi: 3, t0: 2.1, t1: 3, rt: 2.3, b0: 1, b1: 3,
    area: 17, below: 24, area_signed: -7, area_zero: 40, height: 12, sn: 6, end0: "valley",
    end1: "edge", clamp0: "none", clamp1: "trace", state: "detected"}]};
const frames = [];
Object.assign(globalThis, {
  E: {files: [file], seq: 1}, ESP: {mrm: () => true}, CANALI: {isSignal: () => false, areaUnitOf: () => "counts x s"}, PK: {bmode: 0}, intClash: clash,
  QUALITA: {lrAuto: async () => JSON.stringify(reply)}, I18N: {t: k => k, sciE: String},
  guardInt: () => true, hrTrace: () => false, isHid: () => false, iLo: i => i.a, iHi: i => i.b,
  nearMsg() {}, uiSave() {}, draw() {}, pushIh: panel => frames.push(intSnap(panel)),
  addPanel: (type, options) => ({...options, type})
});
Object.assign(window, {QUALITA, MZLAB_VERSION: "test"});
const explore = readFileSync("explore.js", "utf8"), index = readFileSync("file-index.js", "utf8");
const {intRec, snapBase, intSnap, panelRec, reopenPanel} = Function(
  index.slice(0, index.indexOf("/** Moves the file")) +
  picchi.slice(picchi.indexOf("const intSnap ="), picchi.indexOf("// noise stretch")) +
  picchi.slice(picchi.indexOf("function intRec("), picchi.indexOf("// [t0, y0, t1, y1]")) +
  explore.slice(explore.indexOf("function panelRec("), explore.indexOf("let uiTimer")) +
  explore.slice(explore.indexOf("function reopenPanel("), explore.indexOf("function restoreUi(")) +
  "return {intRec, snapBase, intSnap, panelRec, reopenPanel};")();
Object.assign(globalThis, {intRec, snapBase});
"""


TWO_TRACES = LR_SETUP + r"""
E.panels = [p];
E.files.push({...file, sha256:"c".repeat(64)});
p._a.sr.push({...trace, k:1, key:"m|1|tx"});
const manual = {id:42, k:0, key:trace.key, ion:trace.ion, a:2.2, b:2.8, area:19};
let notice;
globalThis.nearMsg = text => { notice = text; };
"""


def test_automatic_runs_respect_exclusions_without_turning_deletes_into_exclusions():
    check(TWO_TRACES + r"""
const {runFiles} = await import("./integra-tutti.js");
I18N.num = String;
window.MANINT = {report() {}, async now() {}};
globalThis.getMrm = async () => [{id:"tx"}];
globalThis.fetch = async () => Response.json({tol:0.1, log:[], windows:[0,1].map(file => ({
  file, tr:0, a:2.1, b:3, line:[2.1,1,3,3], grp:2.3, origin:"auto", sn:6
}))});
for (const integrate of [run, runFiles]) {
  const count = frames.length;
  p.ints = [];
  p.intExclusions = reopen([exclusion(manual, hash)]);
  await integrate(p);
  assert.deepEqual(p.ints.map(it => it.k), [1]);
  assert.match(notice, /canali.batch.excluded/);
  assert.equal(frames.length, count + 1);
  p.intExclusions.push(exclusion({...manual, k:1, key:"m|1|tx"}, E.files[1].sha256));
  p.ints = [];
  await integrate(p);
  assert.deepEqual(p.ints, []);
  assert.equal(frames.length, count + 1);
  assert.match(notice, /canali.batch.excluded/);
  p.intExclusions = [exclusion(manual, "d".repeat(64))];
  await integrate(p);
  assert.deepEqual(p.ints.map(it => it.k), [0,1]);
  p.ints = [];
  await integrate(p);
  assert.deepEqual(p.ints.map(it => it.k), [0,1]);
}
""")


def test_late_manual_window_or_exclusion_protects_the_first_staged_peak():
    check(TWO_TRACES + r"""
for (const action of ["manual", "exclude", "changed", "gone"]) {
  p.ints = [];
  p.intExclusions = [];
  file.sha256 = hash;
  file.gone = false;
  const count = frames.length;
  let calls = 0;
  QUALITA.lrAuto = async () => {
    if (++calls === 2) {
      if (action === "manual") p.ints.push(manual);
      if (action === "exclude") p.intExclusions.push(exclusion(manual, hash));
      if (action === "changed") file.sha256 = "d".repeat(64);
      if (action === "gone") file.gone = true;
    }
    return JSON.stringify(reply);
  };
  await run(p);
  assert.equal(calls, 2);
  if (action === "changed" || action === "gone") {
    assert.deepEqual(p.ints, []);
    assert.equal(frames.length, count);
  } else {
    assert.deepEqual(p.ints.filter(i => i.auto).map(i => i.k), [1]);
    assert.equal(frames.length, count + 1);
    assert.deepEqual(JSON.parse(frames.at(-1)).i, action === "manual" ? [manual] : []);
    if (action === "manual") assert.equal(p.ints[0], manual);
  }
}
""")


def test_peak_tail_flag_survives_edit_reopen_and_restore():
    check(LR_SETUP + r"""
for (const [range, tail] of [[[2.2, 3.1], true], [[2, 2.7], true], [[2.1, 3], undefined]]) {
  p.ints = [];
  let message;
  globalThis.nearMsg = text => { message = text; };
  await run(p, range);
  const it = p.ints[0];
  assert.equal(it.auto.tail, tail);
  assert.equal(message.includes("int.lrAll.tail"), !!tail);
  p.ints[0] = commitEdit(it, {...it, a:2.2, area:14}, hash);
  const panel = reopenPanel(reopen(panelRec(p))), edited = panel.ints[0];
  assert.equal(originalOf(edited, hash).auto.tail, tail);
  const {record} = restoreAuto(panel, edited, hash, clash);
  assert.equal(record.auto.tail, tail);
  assert.deepEqual([record.a, record.b, record.area], [2.1, 3, -7]);
}
""")


def test_every_peak_keeps_signed_result_through_undo_and_notebook_reopen():
    check(LR_SETUP + r"""
await run(p);
assert.equal(frames.length, 1);
assert.deepEqual(JSON.parse(frames[0]).i, []);
const it = p.ints[0], saved = originalOf(it, hash);
assert.equal(saved.area, -7);
assert.equal(saved.auto.area, 17);
assert.equal(saved.below, 24);
assert.deepEqual(saved.my, {a: 1, b: 3});
assert.deepEqual(it.peakHistory.metadata.indices, [1, 3]);
assert.deepEqual(it.peakHistory.metadata.search, [1.5, 3.5]);
assert.deepEqual(it.peakHistory.metadata.method, reply.params);
assert.equal(it.peakHistory.metadata.noise, reply.definitions.sn);
assert.equal(it.peakHistory.metadata.file, file.file);
assert.equal(it.peakHistory.metadata.version, "test");
assert.equal(it.peakHistory.metadata.unit, "counts x s");
assert.equal(it.area, undefined); // Live chart measurement is still pending.
pushIh(p);
it.a = 2.3; it.my.a = 5; it.splits = [2.7]; it.area = 14; snapBase(trace, it);
const reopened = reopenPanel(reopen(panelRec(p))), edited = reopened.ints[0];
assert.ok(protectedPeak(edited, hash));
assert.deepEqual(originalOf(edited, hash), saved);
assert.deepEqual(originalOf(JSON.parse(frames[1]).i[0], hash), saved);
assert.equal(originalOf(edited, "c".repeat(64)), null);
assert.equal(restoreAuto(reopened, edited, hash, clash).record.area, -7);
p.ints = []; file.sha256 = "";
await run(p);
assert.equal(p.ints[0].peakHistory, undefined);
p.ints = []; file.sha256 = hash;
const undoCount = frames.length;
E.files.push({...file, sha256: "d".repeat(64)});
QUALITA.lrAuto = async () => { E.files.reverse(); return JSON.stringify(reply); };
await run(p);
assert.deepEqual(p.ints, []);
assert.equal(frames.length, undoCount);
E.files.reverse();
E.files.push({...file, sha256: "e".repeat(64)});
p._a.sr.push({...trace, k: 2, key: "m|2|tx"});
let calls = 0;
QUALITA.lrAuto = async () => {
  if (++calls === 2) [E.files[0], E.files[1]] = [E.files[1], E.files[0]];
  return JSON.stringify(reply);
};
await run(p);
assert.equal(calls, 2);
assert.deepEqual(p.ints, []);
assert.equal(frames.length, undoCount);
p._a.sr.pop();
E.files = [file];
QUALITA.lrAuto = async () => { E.files = [{...file, sha256: "d".repeat(64)}]; return JSON.stringify(reply); };
await run(p);
assert.deepEqual(p.ints, []);
""")
