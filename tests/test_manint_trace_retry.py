"""Restored manual windows must never yield a report with a missing hidden sample."""
from pathlib import Path
import subprocess


def test_hidden_trace_is_retried_before_reporting():
    code = r"""
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const trace = key => ({key, x: [1, 2], y: [3, 4]});
const panel = {id: 1, title: "XIC", _a: {sr: [trace("a")]}, ints: [{k: 0, key: "a", a: 1, b: 2}]};
let attempts = 0;
const sizes = [], kept = new Map();
Object.assign(globalThis, {
  window: globalThis, CHROM1: {late: () => null}, FILEMEM: {map: () => kept}, ESP: {mrm: () => false}, CANALI: {areaUnitOf: () => "counts x s"}, SAMPLES: {kindOf: () => "sample"}, ptitle: t => t,
  E: {panels: [panel], files: [{file: "a"}, {file: "b"}]}, MANINT: {opts: () => "", wrap: w => w},
  seriesOf: async p => {
    assert.equal(p._only, 1);
    if (++attempts === 1) throw new Error("offline");
    return [trace("b")];
  },
  fetch: async (url, opts) => {
    sizes.push(JSON.parse(JSON.parse(opts.body).windows).length);
    return {ok: true, text: async () => "rows"};
  }
});
await import("data:text/javascript;base64," + readFileSync("integrazioni-tracce.js").toString("base64"));
assert.equal(await MANTR.sync(), true);
panel.ints.push({k: 1, key: "b", a: 1, b: 2});
assert.equal(await MANTR.sync(), null);
assert.equal(MANTR.csv(), "");
assert.equal(await MANTR.sync(), true);
assert.equal(await MANTR.sync(), false);
assert.deepEqual(sizes, [1, 2]);
assert.equal(attempts, 2);
// Both traces change shape at the same total intensity. The old fingerprint alone would reuse the CSV.
globalThis.SUBREF = {eff: () => ({factor: 2}), qs: o => "&factor=" + o.factor};
panel._a.sr[0].y = [5, 2];
globalThis.seriesOf = async p => {
  assert.equal(p._only, 1);
  return [{...trace("b"), y: [6, 1]}];
};
globalThis.fetch = async (url, opts) => {
  const sources = JSON.parse(JSON.parse(opts.body).files);
  assert.deepEqual(sources.map(f => f.transitions[0].y), [[5, 2], [6, 1]]);
  return {ok: true, text: async () => "updated"};
};
assert.equal(await MANTR.sync(), true);
assert.equal(MANTR.csv(), "updated");
assert.equal(await MANTR.sync(), false);
// The places changed: the hidden file answers with its provisional TIC first, and only the real one is measured.
kept.clear();
let real = false;
CHROM1.late = () => real ? null : Promise.resolve().then(() => { real = true; });
globalThis.seriesOf = async () => [{...trace("b"), y: real ? [6, 1] : [9, 9]}];
assert.equal(await MANTR.sync(), false);
"""
    subprocess.run(["node", "--input-type=module", "-e", code], cwd=Path(__file__).resolve().parents[1] / "mzlab/web", check=True)
