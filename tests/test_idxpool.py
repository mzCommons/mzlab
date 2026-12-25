"""Pool of Rust workers that build the .mzidx in the browser (mzlab/web/idxpool.js, run by node with a scripted fake Worker)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "idxpool.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

PRELUDE = f"""
import {{ createPool, poolSize, builderBudget, aiutiNat }} from {JS.as_uri()!r};
const log = [], modules = [], seen = [];
let live = 0, maxLive = 0;
// script(job name, attempt) -> "done" | "die" | "mem" | "unavail" | "fail"
function fake(script) {{
  const attempts = {{}};
  return class {{
    constructor() {{ this.dead = false; live++; maxLive = Math.max(maxLive, live); setTimeout(() => {{ if (!this.dead) this.onmessage({{ data: {{ op: "ready" }} }}); }}, 1); }}
    postMessage(m) {{
      if (m.op === "module") {{ modules.push(m.module === null ? "null" : "set"); return; }}
      const n = m.blob; attempts[n] = (attempts[n] || 0) + 1; log.push("start " + n + "#" + attempts[n] + " b" + m.budget);
      seen.push(m.prep);
      const act = script(n, attempts[n]);
      if (act === "hang") return;
      if (act === "side") {{ setTimeout(() => {{ if (!this.dead) this.onmessage({{ data: {{ op: "side" }} }}); }}, 3); return; }}      // done with its share, it only waits
      setTimeout(() => {{
        if (this.dead) return;
        const msg = {{ done: {{ op: "done", stats: {{ passes: 1 }} }}, mem: {{ op: "error", text: '{{"error_key":"error.memoryBudget","params":{{}}}}', fatal: false }},
                      plan: {{ op: "error", text: '{{"error_key":"error.memoryBudget","params":{{"fase":"indexPeaks","stima_mb":"139","budget_mb":"64","libero_mb":"64","eccesso_mb":"75"}}}}', fatal: false }},
                      die: {{ op: "error", text: "unreachable", fatal: true }}, fail: {{ op: "error", text: '{{"error_key":"err.file.xml","params":{{}}}}', fatal: false }},
                      unavail: {{ op: "unavailable", text: "no wasm" }} }}[act];
        this.onmessage({{ data: msg }});
      }}, 3);
    }}
    terminate() {{ if (!this.dead) {{ this.dead = true; live--; }} }}
  }};
}}
const job = n => ({{ name: n, blob: n, inputs: [], part: n + ".part" }});
const out = async f => console.log(JSON.stringify(await f()));
"""


def run(body):
    code = PRELUDE + "\n" + body
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_builder_budget_is_a_share_of_the_engine_budget_never_below_todays_default():
    # no policy yet: the pool's default; tablet at 192 MB with 2 workers -> 64; computer at 2048 with 4 -> 409; at 3072 -> 512 (the top); a small engine budget keeps 64
    got = run("console.log(JSON.stringify([builderBudget(0, false, 4) ?? null, builderBudget(192, true, 2), builderBudget(2048, false, 4), builderBudget(3072, false, 4), builderBudget(192, false, 4), builderBudget(64, true, 2)]))")
    assert got == [None, 64, 409, 512, 64, 32]


def test_pool_size_rule():
    assert run("console.log(JSON.stringify([poolSize(false, 8), poolSize(false, 3), poolSize(false, 1), poolSize(false, undefined), poolSize(true, 8)]))") == [4, 2, 1, 1, 2]


def test_helpers_of_a_makers_file_only_when_big_and_not_on_a_tablet():
    # an mzML keeps its helpers; the members of a dataset count together; a pool of 2 is an iPad or a phone
    assert run("""const f = mb => ({ files: [{ size: mb * 1048576 }, { size: 4 * 1048576 }] });
console.log(JSON.stringify([aiutiNat(undefined, 2, 2), aiutiNat(f(60), 4, 4), aiutiNat(f(59), 4, 4), aiutiNat(f(900), 2, 2), aiutiNat(f(900), 4, 0)]))""") == [2, 4, 0, 0, 0]


def test_never_more_workers_than_the_limit_and_queue_order():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 2, WorkerClass: fake(() => "done") });
  const rs = await Promise.all("abcde".split("").map(n => p.build(job(n))));
  return { ok: rs.every(r => r.ok), maxLive, starts: log.map(l => l.split("#")[0].slice(6)) };
});""")
    assert got["ok"] and got["maxLive"] <= 2 and got["starts"] == list("abcde")


def test_prioritize_puts_the_list_order_first():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: fake(() => "done") });
  const rs = ["a", "b", "c", "d"].map(n => p.build(job(n)));
  p.prioritize(["d", "c"]);
  await Promise.all(rs);
  return log.map(l => l.split("#")[0].slice(6));
});""")
    assert got == ["a", "d", "c", "b"]          # "a" had already started


def test_a_dead_worker_is_replaced_and_its_file_goes_back_to_the_queue_once():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: fake((n, k) => n === "a" && k === 1 ? "die" : n === "b" ? "die" : "done") });
  const rs = await Promise.all([p.build(job("a")), p.build(job("b")), p.build(job("c"))]);
  return { rs: rs.map(r => r.ok ? "ok" : r.reason), log, live };
});""")
    assert got["rs"] == ["ok", "crash", "ok"] and got["live"] == 0
    assert got["log"][:2] == ["start a#1 b64", "start a#2 b64"]       # retried at once, at the front of the queue


def test_memory_budget_halves_the_pool_and_the_budget_then_gives_up_once():
    got = run("""
await out(async () => {
  const notes = [];
  const p = createPool({ workerUrl: "x", size: 4, budget: 64, notify: (k, q) => notes.push([k, q]), WorkerClass: fake((n, k) => n === "big" ? "mem" : "done") });
  const r = await p.build(job("big"));
  return { r: r.reason, limit: p.limit, notes, log };
});""")
    # the pool is whole again once it has nothing to do: one file that could not reserve memory does not slow the rest of the session
    # one notice per lowering, with the numbers the Diagnostics log keeps (the file's own row says why it failed)
    assert got["r"] == "memory" and got["limit"] == 4
    assert got["notes"] == [["error.poolLowered", {"from": 4, "to": 2, "mb": 32}], ["error.poolLowered", {"from": 2, "to": 1, "mb": 32}]]
    assert got["log"] == ["start big#1 b64", "start big#2 b32"]


def test_a_failed_reservation_halves_the_pool_while_other_files_still_run():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 4, budget: 64, WorkerClass: fake((n, k) => n === "big" && k === 1 ? "mem" : "done") });
  const big = p.build(job("big"));
  const rest = ["a", "b", "c", "d", "e", "f"].map(n => p.build(job(n)));
  await big; const during = p.limit;
  await Promise.all(rest);
  return { during, after: p.limit };
});""")
    assert got["during"] == 2 and got["after"] == 4


def test_a_planned_refusal_is_not_retried_and_keeps_its_numbers_and_the_pool():
    # the builder's own estimate says the file does not fit (error with `fase`): the same budget, or half of it, would refuse it again after one more full read
    got = run("""
await out(async () => {
  const notes = [];
  const p = createPool({ workerUrl: "x", size: 4, budget: 32, notify: k => notes.push(k), WorkerClass: fake((n, k) => n === "dense" ? "plan" : "done") });
  const r = await p.build(job("dense"));
  return { r: r.reason, params: JSON.parse(r.text).params, limit: p.limit, notes, log };
});""")
    assert got["r"] == "memory" and got["limit"] == 4 and got["log"] == ["start dense#1 b32"] and got["notes"] == []
    assert got["params"]["fase"] == "indexPeaks" and got["params"]["stima_mb"] == "139"


def test_no_wasm_means_unavailable_for_every_job():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 2, WorkerClass: fake(() => "unavail") });
  const rs = await Promise.all([p.build(job("a")), p.build(job("b"))]);
  const later = await p.build(job("c"));
  return { rs: rs.map(r => r.reason), later: later.reason, off: p.unavailable() };
});""")
    assert got == {"rs": ["unavailable", "unavailable"], "later": "unavailable", "off": True}


def test_a_worker_that_only_waits_gives_its_place_back_and_cancel_still_ends_it():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: fake((n) => n === "w" ? "side" : "done") });
  const rw = p.build(job("w")), rb = await p.build(job("b"));
  const during = { active: p.active, live };
  p.cancel("w");
  return { b: rb.ok, w: (await rw).reason, during, after: { active: p.active, live } };
});""")
    assert got == {"b": True, "w": "cancelled", "during": {"active": 0, "live": 1}, "after": {"active": 0, "live": 0}}


def test_a_file_error_is_not_retried_and_cancel_stops_a_queued_job():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: fake((n) => n === "a" ? "fail" : "done") });
  const ra = p.build(job("a")), rb = p.build(job("b")), rc = p.build(job("c"));
  p.cancel("b");
  const rs = await Promise.all([ra, rb, rc]);
  return { rs: rs.map(r => r.ok ? "ok" : r.reason), started: log.map(l => l.split("#")[0].slice(6)) };
});""")
    assert got == {"rs": ["error", "cancelled", "ok"], "started": ["a", "c"]}


def test_the_scan_table_request_reaches_the_worker_and_a_prepare_failure_is_a_file_error():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 2, WorkerClass: fake((n) => n === "a" ? "fail" : "done") });
  const mk = n => ({ name: n, blob: n, prep: { size: 5, prints: [n, "p"] }, part: n + ".part" });
  const rs = await Promise.all([p.build(mk("a")), p.build(mk("b"))]);
  return { rs: rs.map(r => r.ok ? "ok" : r.reason), seen, tries: log.filter(l => l.startsWith("start a")).length };
});""")
    assert got["rs"] == ["error", "ok"] and got["tries"] == 1
    assert got["seen"] == [{"size": 5, "prints": ["a", "p"]}, {"size": 5, "prints": ["b", "p"]}]


def test_cancel_while_the_worker_prepares_ends_it_and_frees_the_slot():
    got = run("""
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: fake((n) => n === "a" ? "hang" : "done") });
  const ra = p.build({ name: "a", blob: "a", prep: { size: 5, prints: [] }, part: "a.part" });
  await new Promise(r => setTimeout(r, 20));
  const rb = p.build(job("b"));
  p.cancel("a");
  const rs = await Promise.all([ra, rb]);
  return { rs: rs.map(r => r.ok ? "ok" : r.reason), live, active: p.active };
});""")
    assert got == {"rs": ["cancelled", "ok"], "live": 0, "active": 0}


def test_every_worker_is_told_first_which_module_to_use():
    got = run("""
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: fake(() => "done") });
  await p.build(job("a")); await p.build(job("b"));
  console.log(JSON.stringify([modules, log]));
""")
    assert got == [["null", "null"], ["start a#1 b64", "start b#1 b64"]]


def test_a_late_event_of_an_ended_worker_does_not_end_it_twice():
    got = run("""
await out(async () => {
  const made = [];
  const Cls = class extends fake((n, a) => a === 1 ? "die" : "done") { constructor(...a) { super(...a); made.push(this); } };
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: Cls });
  const r = p.build(job("a"));
  await new Promise(s => setTimeout(s, 8));          // first worker died, second one is running
  made[0].onmessage({ data: { op: "error", text: "late", fatal: true } });
  const res = await r;
  return { ok: res.ok, active: p.active };
});""")
    assert got == {"ok": True, "active": 0}


def test_an_early_failure_of_the_second_worker_is_unavailable_not_a_crash():
    got = run("""
await out(async () => {
  let n = 0;
  const Cls = class {
    constructor() { this.k = ++n; setTimeout(() => { if (this.k === 1) this.onmessage({ data: { op: "ready" } }); else this.onerror({ message: "boom" }); }, 1); }
    postMessage(m) { if (m.op !== "module" && this.k === 1) setTimeout(() => this.onmessage({ data: { op: "error", text: "x", fatal: true } }), 2); }
    terminate() {}
  };
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: Cls });
  const res = await p.build(job("a"));
  return { reason: res.reason, off: p.unavailable() };
});""")
    assert got == {"reason": "unavailable", "off": True}


def test_spill_get_reuses_one_buffer_and_returns_exact_lengths():
    code = """
import { makeSpill } from %r;
const data = new Uint8Array(100).map((_, i) => i);
const sh = { read(b, o) { b.set(data.subarray(o.at, o.at + b.length)); return b.length; } };
const s = makeSpill(sh, () => {}, () => 0);
const a = s.get(0, 10), b = s.get(10, 4), c = s.get(0, 50);
console.log(JSON.stringify({ la: a.length, lb: b.length, lc: c.length, b0: b[0], same: a.buffer === b.buffer, grew: c.buffer !== a.buffer }));
""" % (JS.with_name("idx-spill.js").as_uri(),)
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == {"la": 10, "lb": 4, "lc": 50, "b0": 10, "same": True, "grew": True}


def test_spill_share_counts_a_piece_read_again_once():
    # a dense range of m/z is read again by each of its rounds: the bar must not stand at the end of the stage half way
    code = """
import { makeSpill } from %r;
const sh = { read: b => b.length };
const s = makeSpill(sh, () => {}, (_, d) => d.length), out = [s.share()];
for (let k = 0; k < 4; k++) s.put(k * 10, new Uint8Array(10));
for (const off of [0, 10, 10, 20, 30]) { s.get(off, 10); out.push(s.share()); }
console.log(JSON.stringify(out));
""" % (JS.with_name("idx-spill.js").as_uri(),)
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == [0, 0.25, 0.5, 0.5, 0.75, 1]


@pytest.mark.parametrize("copied,least,read,stops", [
    (False, 2, 0.4, 60),         # what is written, twice, passes the room: sure
    (False, 1.6, 0.4, 70),       # a maker's 64-bit peaks may shrink in the index
    (True, 2, 0.4, 30),          # 30 bytes at 40 % of the file: 150 in all, the copy can be given back
    (True, 2, 0.1, 60),          # too early to tell from the share read
    (True, 2, 1, 60)])
def test_a_build_that_cannot_fit_stops_as_soon_as_it_is_known(copied, least, read, stops):
    code = """
import { makeSpill } from %r;
let full = 0; const s = makeSpill({}, (off, n) => { full = off + n; }, (_, d) => d.length, { room: 110, read: () => %s, copied: %s, least: %s });
try { for (let k = 0; k < 20; k++) s.put(k * 10, new Uint8Array(10)); } catch (e) { full = [full, e.message]; }
console.log(JSON.stringify(full));
""" % (JS.with_name("idx-spill.js").as_uri(), read, str(copied).lower(), least)
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == [stops, "storage full"]


def test_write_full_turns_silent_loss_of_written_bytes_into_a_short_write():
    # a handle that accepts every write but keeps only the first 1000 bytes of the file (an ephemeral window past its real limit)
    code = """
import { writeFull } from %r;
const keep = 1000, file = new Uint8Array(4000);
const sh = { write(b, o) { for (let i = 0; i < b.length; i++) if (o.at + i < keep) file[o.at + i] = b[i]; return b.length; },
             read(b, o) { for (let i = 0; i < b.length; i++) b[i] = file[o.at + i]; return b.length; } };
const data = o => new Uint8Array(500).map((_, i) => 1 + ((o + i) %% 250));
console.log(JSON.stringify([0, 500, 1000, 1500, 100].map(off => writeFull(sh, data(off), off))));
""" % (JS.with_name("archivio.js").as_uri(),)
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == [500, 500, 499, 499, 500]


def test_one_failed_start_is_retried_on_a_fresh_worker_and_does_not_turn_the_pool_off():
    got = run("""
await out(async () => {
  let n = 0;
  const Cls = class {
    constructor() { this.k = ++n; setTimeout(() => { if (this.k === 1) this.onerror({ message: "module fetch failed" }); else this.onmessage({ data: { op: "ready" } }); }, 1); }
    postMessage(m) { if (m.op !== "module") setTimeout(() => this.onmessage({ data: { op: "done", stats: {} } }), 2); }
    terminate() {}
  };
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: Cls });
  const a = await p.build(job("a")), b = await p.build(job("b"));
  return { a: a.ok, b: b.ok, off: p.unavailable() };
});""")
    assert got == {"a": True, "b": True, "off": False}


def test_a_pool_turned_off_by_two_failed_starts_tries_again_after_the_pause():
    got = run("""
await out(async () => {
  let n = 0;
  const Cls = class {
    constructor() { this.k = ++n; setTimeout(() => { if (this.k <= 2) this.onerror({ message: "boom" }); else this.onmessage({ data: { op: "ready" } }); }, 1); }
    postMessage(m) { if (m.op !== "module") setTimeout(() => this.onmessage({ data: { op: "done", stats: {} } }), 2); }
    terminate() {}
  };
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: Cls, offMs: 250 });
  const a = await p.build(job("a")), offThen = p.unavailable(), soon = await p.build(job("b"));
  await new Promise(r => setTimeout(r, 400));
  const later = await p.build(job("c"));
  return { a: a.reason, offThen, soon: soon.reason, later: later.ok, off: p.unavailable() };
});""")
    assert got == {"a": "unavailable", "offThen": True, "soon": "unavailable", "later": True, "off": False}


def test_a_tablet_the_page_names_gets_a_gate_of_two_workers_even_if_the_worker_took_it_for_a_computer():
    # an iPad with the Mac user agent: in a worker `maxTouchPoints` does not exist, so only the policy of the page knows it is small
    got = run("""
import { makeGate, fitGate } from %r;
await out(async () => {
  const gate = makeGate(poolSize(false, 8));
  const before = gate.size;
  fitGate(gate, true, 8);
  const p = createPool({ workerUrl: "x", size: 4, gate, WorkerClass: fake(() => "done") });
  const rs = await Promise.all("abcde".split("").map(n => p.build(job(n))));
  const pc = makeGate(4); fitGate(pc, false, 8);
  return { before, after: gate.size, ok: rs.every(r => r.ok), maxLive, computer: pc.size };
});""" % JS.as_uri())
    assert got == {"before": 4, "after": 2, "ok": True, "maxLive": 2, "computer": 4}


def test_the_engine_takes_the_size_of_the_device_from_the_policy_of_the_page():
    src = (JS.parent / "rust-worker.js").read_text(encoding="utf-8")
    policy = src[src.index("function applyPolicy("):]
    policy = policy[: policy.index("\n}\n")]
    assert "fitGate(gate, true" in policy and "m.small" in policy


# a worker of plain mzML files whose `done` tells the size of its memory; made = workers started, live = not closed yet
KEPT = """
  const plain = (n, more) => ({ name: n, blob: n, prep: { size: 1 }, part: n + ".part", ...more });
  let made = 0; const by = [];
  const kept = (heap, act = () => "done") => { const F = fake(act); return class extends F {
    constructor() { super(); this.id = ++made; const self = this; let on = null;
      Object.defineProperty(this, "onmessage", { set(f) { on = f; }, get() { return on && (ev => on.call(self, ev.data.op === "done" ? { data: { ...ev.data, heap } } : ev)); } }); }
    postMessage(m) { if (m.op !== "module") by.push(m.blob + "@" + this.id); super.postMessage(m); } }; };
"""


def test_a_worker_with_a_small_memory_takes_the_next_mzml_and_is_closed_when_none_comes():
    got = run(KEPT + """
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 2, WorkerClass: kept(20 << 20) });
  const r = await Promise.all(["a", "b", "c", "d", "e"].map(n => p.build(plain(n))));
  const after = [live, p.active];
  await new Promise(s => setTimeout(s, 600));
  return { ok: r.every(x => x.ok), made, maxLive, after, end: live, files: by.map(x => x[0]).sort().join("") };
});""")
    assert got == {"ok": True, "made": 2, "maxLive": 2, "after": [2, 0], "end": 0, "files": "abcde"}


def test_a_worker_whose_memory_grew_or_that_did_another_kind_of_job_is_closed_at_once():
    got = run(KEPT + """
await out(async () => {
  const big = createPool({ workerUrl: "x", size: 1, WorkerClass: kept(200 << 20) });
  await big.build(plain("a")); await big.build(plain("b"));
  const one = [made, live]; made = 0;
  const nat = createPool({ workerUrl: "x", size: 1, WorkerClass: kept(20 << 20) });
  await nat.build(plain("a", { nat: {} })); await nat.build(plain("b", { msg: { op: "x" } })); await nat.build(job("c"));
  return [one, [made, live]];
});""")
    assert got == [[2, 0], [3, 0]]


def test_a_file_that_kills_a_reused_worker_is_tried_again_on_a_new_one_and_a_cancel_closes_the_worker():
    got = run(KEPT + """
await out(async () => {
  const p = createPool({ workerUrl: "x", size: 1, WorkerClass: kept(20 << 20, (n, a) => n === "b" && a === 1 ? "die" : n === "h" ? "hang" : "done") });
  await p.build(plain("a")); const b = await p.build(plain("b")), used = [...by];
  await p.build(plain("c")); const h = p.build(plain("h")); await new Promise(s => setTimeout(s, 10)); p.cancel("h");
  const left = [live, p.active], reason = (await h).reason;
  return { ok: b.ok, used, left, reason };
});""")
    assert got == {"ok": True, "used": ["a@1", "b@1", "b@2"], "left": [0, 0], "reason": "cancelled"}
