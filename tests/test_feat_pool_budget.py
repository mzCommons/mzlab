"""Budget of the pool of feat-worker.js and of the run of feat-run.js (TP_Mine/files, run by node with a scripted fake Worker): the working memory of a step follows the engine
of the page, and a phase that fits only in the high budget asks once."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

FILES = Path(__file__).resolve().parent.parent / "TP_Mine" / "files"
JS = FILES / "feat-worker.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

PRELUDE = f"""
import {{ createFeatPool, budgetOf, holdOf }} from {JS.as_uri()!r};
import {{ runFeatPipeline }} from {(FILES / 'feat-run.js').as_uri()!r};
const seen = [], held = [];
// the fake worker: `align` is refused with error.featMemory when its budget is under `need` MB
const fake = need => class {{
  postMessage(m) {{
    setTimeout(() => {{
      if (m.op === "init" || m.op === "alias") return this.onmessage({{ data: {{ id: m.id, ok: true, crate: "x" }} }});
      if (m.op === "file_key" || m.op === "check_stored" || m.op.startsWith("fs.")) return this.onmessage({{ data: {{ id: m.id, ok: true, text: "" }} }});   // the cache of the detections is not under test here
      if (m.op === "detect") held.push(m.holdMb);
      if (m.op === "detect") return this.onmessage({{ data: {{ id: m.id, ok: true, bytes: new Uint8Array(1), mem: 1048576 }} }});
      seen.push(m.budgetMb);
      if ((m.budgetMb || 192) < need) return this.onmessage({{ data: {{ id: m.id, error: {{ key: "error.featMemory", params: {{ fase: "align", stima_mb: String(need), budget_mb: String(m.budgetMb || 192), libero_mb: "100" }} }} }} }});
      this.onmessage({{ data: {{ id: m.id, ok: true, bytes: new Uint8Array(1), mem: 1048576 }} }});
    }}, 1);
  }}
  terminate() {{}}
}};
const wasm = {{ feat: {{ jsUrl: "j", wasmUrl: "w" }} }};
const pool = (need, o = {{}}) => createFeatPool({{ workerUrl: "x", size: 1, idleMs: 0, wasm, WorkerClass: fake(need), ...o }});
const out = async f => console.log(JSON.stringify(await f()));
"""


def run(body):
    r = subprocess.run(["node", "--input-type=module", "-e", PRELUDE + "\n" + body], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_the_budget_is_the_option_then_the_engine_of_the_page_then_zero():
    assert run("""
globalThis.MZLAB_RUST = { choice: { mb: 1024, high_mb: 3072 } };
const a = budgetOf({}), b = budgetOf({ budgetMb: () => 512 });
globalThis.MZLAB_RUST.budgetMb = 192;                       // the supervisor lowered it
const c = budgetOf({});
delete globalThis.MZLAB_RUST;
console.log(JSON.stringify([a, b, c, budgetOf({})]));""") == [1024, 512, 192, 0]


def test_the_pool_is_the_cores_but_one_up_to_a_cap_of_four_that_a_hidden_knob_can_move():
    """The Flow page reads `?workers=N` for a test of more workers; the pool never passes the cores but one, nor 16."""
    got = run("import { poolSize } from " + json.dumps(JS.as_uri()) + ";\nconsole.log(JSON.stringify([poolSize(false, 12), poolSize(false, 12, 8), poolSize(false, 6, 8), poolSize(false, 40, 99), poolSize(false, 12, 0), poolSize(true, 12, 8), poolSize(false, 1, 8)]))")
    assert got == [4, 8, 5, 16, 4, 2, 1]


def test_the_weak_candidates_the_page_kept_go_to_the_alignment_and_free_closes_the_idle_workers():
    """A Flow run stores the .mzfeatf and its weak candidates and reads both again: the alignment gets them beside the bytes read, and does not detect the file again."""
    assert run("""
const got = [], alive = new Set();
class W {
  constructor() { alive.add(this); }
  terminate() { alive.delete(this); }
  postMessage(m) {
    if (m.op === "align") got.push(m.weak ? m.weak.map(w => w && [...w]) : null);
    setTimeout(() => this.onmessage({ data: { id: m.id, ok: true, crate: "x", bytes: new Uint8Array([m.path === "b" ? 2 : 1]), ...(m.op === "detect" && m.path === "a" ? { weak: new Uint8Array([7]) } : {}), mem: 0 } }), 1);
  }
}
const p = pool(0, { WorkerClass: W }), [a, b] = await p.detectAll([{ name: "a", path: "a" }, { name: "b", path: "b" }], "{}");
const kept = [p.weak.take(a), p.weak.take(a), p.weak.take(b)].map(w => w && [...w]), c = a.slice(), d = b.slice();
p.weak.give(c, new Uint8Array([7]));
await p.align([c, d], ["a", "b"], "{}"); await p.align([a, d], ["a", "b"], "{}");
const n = alive.size; p.free();
console.log(JSON.stringify([kept, got, n, alive.size]));""") == [[[7], None, None], [[[7], None], None], 1, 0]


RUN = '{ files: [{ name: "a", path: "a" }], recipe: "{}", parent: null }'


def test_budget_of_is_the_option_then_the_engine_then_zero_and_set_budget_gives_back_the_old_one():
    assert run("""
const p = pool(0, { budgetMb: 300 });
console.log(JSON.stringify([budgetOf({ budgetMb: 300 }), p.setBudget(700), budgetOf({ budgetMb: 700 })]));""") == [300, 300, 700]


def test_a_step_runs_with_the_safe_budget_of_the_engine_of_the_page():
    assert run("""
globalThis.MZLAB_RUST = { choice: { mb: 1024, high_mb: 3072 } };
await out(async () => { await pool(0).align([new Uint8Array(1)], ["p"], "{}"); return seen; });""") == [1024]


def test_a_phase_that_fits_only_in_the_high_budget_asks_once_runs_again_and_gives_the_budget_back():
    got = run("""
globalThis.MZLAB_RUST = { choice: { mb: 512, high_mb: 3072 } };
await out(async () => {
  const asked = [], p = pool(1400), r = { ...%s, askMore: async i => { asked.push(i); return true; } };
  await runFeatPipeline(p, r);
  const during = seen.slice();
  await p.align([new Uint8Array(1)], ["p"], "{}").catch(() => {});        // refused again: the pool works at the safe budget
  return { during, after: seen.slice(during.length), asked };
});""" % RUN)
    assert got["during"] == [512, 3072] and got["after"] == [512]       # the budget of the pool is the safe one again when the run ends
    assert got["asked"] == [{"fase": "align", "stima_mb": 1400, "budget_mb": 512, "libero_mb": 100, "high_mb": 3072}]


def test_a_refusal_goes_on_when_the_user_says_no_or_the_estimate_is_over_the_high_budget_or_nobody_is_asked():
    got = run("""
globalThis.MZLAB_RUST = { choice: { mb: 512, high_mb: 3072 } };
await out(async () => {
  const keys = [];
  const t = async (need, askMore) => { try { await runFeatPipeline(pool(need), { ...%s, askMore }); keys.push("ok"); } catch (e) { keys.push(e.key + ":" + e.params.stima_mb + ":" + e.params.files); } };
  await t(1400, async () => false);
  await t(4000, async () => { throw new Error("must not ask over the high budget"); });
  await t(1400, undefined);
  return { keys, seen };
});""" % RUN)
    assert got["keys"] == ["error.featMemory:1400:1", "error.featMemory:4000:1", "error.featMemory:1400:1"]
    assert got["seen"] == [512, 512, 512]                        # never run at the high budget without the yes


def test_progress_from_inside_a_call_reaches_the_step_callback_and_the_call_still_resolves():
    body = """
class W { postMessage(m) { setTimeout(() => {
  if (m.op === "init" || m.op === "alias") return this.onmessage({ data: { id: m.id, ok: true, crate: "x" } });
  this.onmessage({ data: { id: m.id, progress: [1, 4] } });
  this.onmessage({ data: { id: m.id, progress: [4, 4] } });
  this.onmessage({ data: { id: m.id, ok: true, bytes: new Uint8Array(1), mem: 1 } });
}, 1); } terminate() {} }
const steps = [];
const p = createFeatPool({ workerUrl: "x", size: 1, idleMs: 0, wasm, WorkerClass: W, onStep: s => steps.push([s.name, s.done, s.total]) });
await out(async () => { const r = await p.detectAll([{ name: "a", path: "a" }], "{}"); return { n: r.length, steps }; });
"""
    assert run(body) == {"n": 1, "steps": [["a", 1, 4], ["a", 4, 4]]}


def test_steps_that_run_together_share_the_budget_and_a_step_alone_keeps_all_of_it():
    # two series aligned at once in a pool of 2 workers: 1024 MB of the page for both, not 1024 each; then one alone gets it whole
    assert run("""
globalThis.MZLAB_RUST = { choice: { mb: 1024, high_mb: 3072 } };
await out(async () => {
  const p = pool(0, { size: 2 });
  await Promise.all([p.align([new Uint8Array(1)], ["a"], "{}"), p.align([new Uint8Array(1)], ["b"], "{}")]);
  await p.align([new Uint8Array(1)], ["c"], "{}");
  return seen;
});""") == [512, 512, 1024]


def test_a_shared_budget_never_drops_under_64_mb_nor_rises_over_the_budget():
    assert run("""
import { shareOf } from %r;
console.log(JSON.stringify([shareOf(1024, 1), shareOf(1024, 4), shareOf(192, 4), shareOf(48, 4), shareOf(0, 4)]));""" % JS.as_uri()) == [1024, 256, 64, 48, 0]


def test_the_detections_at_once_keep_at_most_a_quarter_of_the_budget_of_the_page():
    got = run("""
const at = mb => [1, 2, 4].map(n => holdOf(mb, n));
const files = n => Array.from({ length: n }, (_, i) => ({ name: "f" + i, path: "f" + i }));
globalThis.MZLAB_RUST = { choice: { mb: 512, high_mb: 1024 } };
await out(async () => {
  await pool(0, { size: 4 }).detectAll(files(6), "{}");
  const many = held.splice(0);
  await pool(0, { size: 4 }).detectAll(files(1), "{}", 1024);              // the high budget the user agreed to is for the step, not for the copy
  return { levels: [0, 96, 512, 1024, 2048].map(at), many, one: held };
});""")
    assert got["levels"] == [[48, 24, 12], [24, 12, 6], [64, 64, 32], [64, 64, 64], [64, 64, 64]]
    assert len(got["many"]) == 6 and got["many"][:4] == [32] * 4 and max(got["many"]) <= 64
    assert got["one"] == [64]


def test_two_jobs_on_one_index_run_together_only_where_two_readers_can_open_it():
    body = """
let now = 0, most = 0;
class W {
  postMessage(m) {
    const run = m.op === "work"; if (run) most = Math.max(most, ++now);
    setTimeout(() => { if (run) now--; this.onmessage({ data: { id: m.id, ok: true, text: "t", crate: "x" } }); }, 5);
  }
  terminate() {}
}
const p = createFeatPool({ workerUrl: "x", size: 2, idleMs: 0, wasm, WorkerClass: W, together: Promise.resolve(TOGETHER) });
await Promise.all([["a", "b"], ["b"]].map(paths => p.ident("feat", "work", { paths })));
console.log(JSON.stringify(most));"""
    assert run(body.replace("TOGETHER", "true")) == 2
    assert run(body.replace("TOGETHER", "false")) == 1
    assert run(body.replace(", together: Promise.resolve(TOGETHER)", "")) == 1


def test_a_worker_that_keeps_much_memory_starts_again_before_a_step_of_another_module():
    """`held` is what the modules of a worker keep: over 256 MB the next module gets a new worker, a job of a loaded module stays where it is."""
    body = """
let made = 0, ended = 0; const at = [];
class W {
  constructor() { this.n = ++made; }
  postMessage(m) {
    if (m.op === "work") at.push(this.n);
    setTimeout(() => this.onmessage({ data: { id: m.id, ok: true, text: "t", crate: "x", held: HELD * 1048576 } }), 1);
  }
  terminate() { ended++; }
}
const two = { feat: { jsUrl: "j", wasmUrl: "w" }, table: { jsUrl: "j", wasmUrl: "t" } };
const p = createFeatPool({ workerUrl: "x", size: 1, idleMs: 0, wasm: two, WorkerClass: W });
for (const mod of ["feat", "feat", "table", "table"]) await p.ident(mod, "work", {});
console.log(JSON.stringify([at, made, ended]));"""
    assert run(body.replace("HELD", "300")) == [[1, 1, 2, 2], 2, 1]
    assert run(body.replace("HELD", "200")) == [[1, 1, 1, 1], 1, 0]
