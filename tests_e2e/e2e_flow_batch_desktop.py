"""Desktop Flow stage readers expire even when native IPC is delayed; the earlier queue is cleared before the saved batch is replaced."""
# covers: flow/lazy/flow-batch-desktop.js
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]

SETUP = """() => {
  window.MZLAB_DESKTOP = true;
  window.QTOOLS = {flowBoot: async () => ({lists: []})};
  const plan = {steps: [{id: "g", step: "features.gapfill@1"}, {id: "p", step: "tp.link@1"}]};
  const batch = {groups: () => 2, group: k => JSON.stringify({id: String(k), plan}), free() {}};
  window.FLOW = {
    batch: {own: b => b, ownOf: () => null, named: run => run}, registry: () => plan, planWasm: {batch: async () => batch},
    desktopPost: async op => {
      if (op === "flow/batch/start") {
        started.resolve();
        return finished.promise;
      }
      if (op === "flow/batch/events") return JSON.stringify(events.splice(0));
      if (op === "flow/batch/cancel") return "{}";
      throw Error(op);
    },
  };
  window.reads = 0;
  window.fetch = async () => {
    reads++;
    const reply = new Uint8Array(9);
    reply[0] = 1;
    reply[8] = 42;
    await window.pending;
    return new Response(reply);
  };
}"""

CHECK = """async cancel => {
  const batch = FLOW.batch, stages = [];
  window.started = Promise.withResolvers();
  window.finished = Promise.withResolvers();
  window.events = [];
  // Poll at controlled points, independently of wall time.
  window.setTimeout = callback => { window.poll = callback; return 0; };
  const run = batch.start({files: []}, {onStage: item => stages.push(item)});
  await started.promise;
  const send = (group, instance, state) => events.push({group, event: {kind: "node", instance, state}});
  send("0", "g", "done");
  send("1", "g", "done");
  await poll();
  const [first, other] = stages;
  const gate = Promise.withResolvers();
  window.pending = gate.promise;
  const delayed = first.read();
  send("0", "p", "reused");
  await poll();
  gate.resolve();
  const product = stages[2];
  send("0", "g", "done");
  await poll();
  if (stages.length !== 3) throw Error("Late event replaced the product stage");
  const valid = (await other.read())[0] === 42 && (await product.read())[0] === 42;
  const before = reads;
  const stale = await delayed === null && await first.read() === null && reads === before;
  const stop = Promise.withResolvers();
  window.pending = stop.promise;
  const closing = product.read();
  if (cancel) {
    batch.cancel();
    stop.resolve();
    if (await closing !== null) throw Error("Read survived cancellation");
  }
  finished.resolve('{"groups":[]}');
  const final = await run;
  stop.resolve();
  const count = reads;
  const expired = await closing === null && await product.read() === null && reads === count;
  return {valid, stale, expired, unchanged: final.json === '{"groups":[]}'};
}"""

# `beforeReplace` of a new study runs before the engine is asked to start; a study added to a queue (`run`) replaces nothing
ORDER = """async () => {
  window.setTimeout = () => 0;
  window.events = [];
  const seen = [], post = FLOW.desktopPost, orders = [];
  FLOW.desktopPost = async (op, body) => { seen.push(op); return post(op, body); };
  for (const run of ["", "queue-1"]) {
    seen.length = 0;
    window.started = Promise.withResolvers();
    window.finished = Promise.withResolvers();
    const job = FLOW.batch.start({files: []}, {run, beforeReplace: async () => { seen.push("beforeReplace"); }});
    await started.promise;
    orders.push(seen.join(" "));
    finished.resolve('{"groups":[]}');
    await job;
  }
  return orders;
}"""

with sync_playwright() as playwright:
    browser = playwright.chromium.launch()
    for cancel in (False, True):
        page = browser.new_page()
        page.evaluate(SETUP)
        page.add_script_tag(path=ROOT / "flow/lazy/flow-batch-desktop.js")
        checks = page.evaluate(CHECK, cancel)
        assert all(checks.values()), (cancel, checks)
        page.close()
    page = browser.new_page()
    page.evaluate(SETUP)
    page.add_script_tag(path=ROOT / "flow/lazy/flow-batch-desktop.js")
    orders = page.evaluate(ORDER)
    assert orders == ["beforeReplace flow/batch/start", "flow/batch/start"], orders
    browser.close()
