"""Hold the real SiteClient's frame load event until after Send."""
from pathlib import Path
import subprocess
import unittest


class PortTest(unittest.TestCase):
    def test_delayed_transport(self):
        subprocess.run(["node", "--input-type=module", "-e", r"""
import assert from "node:assert/strict";
globalThis.window = new EventTarget();
globalThis.location = { origin: "https://example.org" };
globalThis.document = { createElement() {
  return Object.assign(new EventTarget(), { setAttribute() {}, remove() {}, contentWindow: { postMessage() {} } });
}};
globalThis.MessageChannel = class {};
globalThis.Worker = class {
  ops = [];
  postMessage({op, id}) {
    this.ops.push(op);
    if (op === "send") queueMicrotask(() => this.onmessage({data: {id, done: true}}));
  }
  terminate() {}
};
const timers = new Map();
globalThis.setTimeout = (fn, ms) => { assert(ms > 0 && ms <= 30000); timers.set(fn, ms); return fn; };
globalThis.clearTimeout = fn => timers.delete(fn);
const { SiteClient } = await import("./llm-clienti.js");
const { grant, revoke, CLASSES } = await import("./llm-consenso.js");
for (const action of ["send", "raw", "abort", "revoke", "timeout", "replace", "close", "replay"]) {
  grant("p", CLASSES);
  const c = new SiteClient();
  const attach = () => c.attach({appendChild() {}}, {id: "p"}, {}, "");
  attach();
  const frame = c.frame;
  const result = action === "raw" ? c.sendRaw("p", "m", "{}", () => {}) :
    c.send({provider: "p"}, () => {}, action === "replay");
  if (action === "replay") { await result; assert.deepEqual(c.worker.ops, ["send"]); continue; }
  assert.deepEqual(c.worker.ops, [], action);
  if (action === "abort") c.stop();
  if (action === "revoke") revoke("p");
  if (action === "timeout") for (const fn of [...timers.keys()]) { timers.delete(fn); fn(); }
  if (action === "replace") attach();
  if (action === "close") c.close();
  frame.dispatchEvent(new Event("load"));
  if (action === "timeout") await assert.rejects(result, {key:"err.llm.network", params:{reason:"noport"}});
  else if (action === "revoke") await assert.rejects(result, {key:"err.llm.consent"});
  else await result;
  const sent = ["send","raw"].includes(action);
  assert.deepEqual(c.worker.ops, sent ? ["port","send"] : ["replace","close"].includes(action) ? [] : ["port"], action);
  assert.equal(timers.size + c.calls.size + c.sinks.size, 0);
}
// the Flow panel moves the frame, which loads it again: the new document gets its own init and port
const moved = new SiteClient(), inits = [];
moved.attach({appendChild() {}}, {id: "p"}, {}, "");
moved.frame.contentWindow.postMessage = m => inits.push(m.op);
for (let i = 0; i < 2; i++) moved.frame.dispatchEvent(new Event("load"));
assert.deepEqual([inits, moved.worker.ops], [["init", "init"], ["port", "port"]]);
"""], cwd=Path(__file__).resolve().parents[1] / "mzlab/web/llm", check=True)
