"""Late replies must not complete cancelled Variants runs."""
from pathlib import Path
import subprocess


SCRIPT = r"""
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
globalThis.window = globalThis;
globalThis.MAPPA = {grow() {}};
globalThis.I18N = {t: key => key};
globalThis.h = strings => strings[0];
globalThis.raw = value => value;
globalThis.MZLAB_RUST_READY = {rpc: async () => ({info: "{}"})};
const load = (file, extra = "") => import("data:text/javascript;base64," +
  Buffer.from(readFileSync(file, "utf8") + extra).toString("base64"));
const {cancel} = await load("mappa-tabella-run.js", "\nexport {cancel};");
const {variants, again} = await load("mappa-tabella-varianti.js");
for (const desktop of [true, false]) for (const stop of [true, false]) {
  globalThis.MZLAB_DESKTOP = desktop;
  const status = {}, host = {querySelectorAll: () => []};
  let release, notify;
  const started = new Promise(resolve => { notify = resolve; });
  const late = () => new Promise(resolve => { release = resolve; notify(); });
  const answer = JSON.stringify({planned: 3, done: 3, trials: [], subset: {files: []}});
  const pool = {ident: async (_, op) => {
    if (op === "estimate_opt_plan") return JSON.stringify({files: [], trials: [{}, {}, {}]});
    if (op === "estimate_opt_render") return late();
    return "{}";
  }};
  const web = {kit: {poolIfAny: () => null, getPool: () => pool, listIdx: () => []},
               run: async () => ({table: {}})};
  const F = {desktopPost: late, runners: {web}, basePlan: () => ({steps: []}),
             findStep() {}, setPreset() {}, setParam() {}};
  const z = {F, S: {reg: {byId: new Map()}},
             box: {querySelector: key => key === ".mzft-s" ? status : host}};
  const busy = [];
  const running = variants({}, z, {names: ["sample"], busy: value => busy.push(value)});
  await started;
  if (stop) cancel(z);
  release(answer);
  await running;
  again({}, z, () => {});
  assert.equal(status.textContent, stop ? "mapft.opt.stopped" : "mapft.opt.done");
  assert.equal(z.opt, stop ? null : answer);
  assert.equal(Boolean(host.innerHTML), !stop);
  assert.deepEqual(busy, [true, false]);
}
"""


def test_cancel_while_waiting_for_the_final_reply():
    web = Path(__file__).resolve().parents[1] / "mzlab" / "web"
    subprocess.run(["node", "--input-type=module"], input=SCRIPT, text=True,
                   cwd=web, check=True, timeout=30)
