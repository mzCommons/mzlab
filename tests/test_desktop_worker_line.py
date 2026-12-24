"""The order of the requests in the worker of the desktop app (crates/mzlab-desktop/shim/desktop-worker.js, FILES-PUT-BATCH).

The worker runs in Node with a `fetch` whose answers the test lets go one at a time. With many files the samples and the entries must be asked together;
the files must say their place in the list, and clearing, removing and booting the list must wait for what was sent before and hold what is sent after."""
import json
import subprocess
from pathlib import Path

WORKER = Path(__file__).resolve().parent.parent / "crates/mzlab-desktop/shim/desktop-worker.js"

HARNESS = """
const fs = require("fs"), vm = require("vm");
const open = [], turns = [];
const ctx = { navigator: { userAgent: "Linux" }, console, Map, Set, WeakMap, File, Blob, URLSearchParams, setTimeout, clearTimeout, setInterval, clearInterval,
  postMessage: () => {},
  fetch: (u, o) => new Promise(ok => {
    const op = o && o.body ? JSON.parse(o.body) : { op: u.split("/").pop().split("?")[0] }, k = op.op + (op.name ? ":" + op.name : "");
    if (op.turn) turns.push(op.turn); open.push([k, () => ok({ status: 200, text: async () => '{"id":1,"hit":false}', json: async () => ({ id: 1 }), arrayBuffer: async () => new ArrayBuffer(8) })]);
  }) };
ctx.self = ctx.globalThis = ctx;
vm.createContext(ctx); vm.runInContext(fs.readFileSync(process.argv[1], "utf8"), ctx);
const settle = () => new Promise(r => setTimeout(r, 5));
let id = 0;
const blob = new File([], "f", { type: "application/x-mzlab-file;id=7" });
const send = async (op, name) => { ctx.onmessage({ data: { id: ++id, op, name, blob, members: [] } }); await settle(); };
const answer = async k => { const i = open.findIndex(x => x[0] === k); if (i < 0) throw new Error("not asked: " + k + " in " + open.map(x => x[0])); open.splice(i, 1)[0][1](); await settle(); };
const waiting = () => open.map(x => x[0]);
"""


def run(body):
    js = HARNESS + "(async()=>{" + body + "})().then(r=>{console.log(JSON.stringify(r));process.exit(0)},e=>{console.error(e);process.exit(1)})"
    p = subprocess.run(["node", "-e", js, str(WORKER)], capture_output=True, text=True, timeout=60)
    assert p.returncode == 0, p.stderr
    return json.loads(p.stdout)


def test_samples_and_entries_do_not_wait_for_a_slow_request():
    r = run("""await send("lr_items"); await send("lr_entry","a"); await send("lr_entry","b"); await send("natsamples","c"); await send("natsamples","d"); await send("lr_formula");
      return waiting()""")
    assert r == ["lr_items", "lr_entry:a", "lr_entry:b", "natsamples:c", "natsamples:d"]


def test_files_arrive_together_and_each_says_its_place():
    r = run("""await send("lr_items"); await send("lr_put","a"); await send("lr_warm_claim","b"); await send("lr_put","c"); return [waiting(), turns]""")
    assert r[0] == ["lr_items", "lr_put:a", "lr_warm_claim:b", "lr_put:c"]
    a, b, c = r[1]
    assert a < b < c < 2**53 and a > 1_700_000_000_000


def test_a_file_keeps_the_place_of_its_first_request_whatever_answers_first():
    r = run("""await send("lr_warm_claim","a"); await send("lr_warm_claim","b"); await answer("lr_warm_claim:b"); await send("lr_put","b"); await answer("lr_warm_claim:a"); await send("lr_put","a");
      await send("lr_put","b"); return turns""")
    a, b, put_b, put_a, again = r
    assert a < b and put_b == b and put_a == a and again > b


def test_clearing_the_list_waits_for_what_came_before_and_holds_what_comes_after():
    for op in ("lr_clear", "lr_boot", "lr_remove"):
        r = run(f"""const s=[]; await send("lr_items"); await send("lr_put","a"); await send("lr_entry","b"); await send("{op}");
          await send("lr_put","c"); await send("lr_entry","d"); await send("lr_formula"); s.push(waiting());
          await answer("lr_put:a"); await answer("lr_items"); s.push(waiting()); await answer("lr_entry:b"); s.push(waiting()); await answer("{op}"); s.push(waiting().sort()); return s""")
        assert r == [["lr_items", "lr_put:a", "lr_entry:b"], ["lr_entry:b"], [op], ["lr_entry:d", "lr_formula", "lr_put:c"]]


def test_a_reset_is_not_overtaken_by_the_open_after_it():
    r = run("""await send("reset"); await send("idxopen","a"); return waiting()""")
    assert r == ["reset"]


def test_the_samples_to_name_reach_the_engine():
    """APP-SAMPLE-LABELS: without its members the engine refuses `natlabels`, and two samples of one name lose their number."""
    r = run("""const sent = []; const f = ctx.fetch; ctx.fetch = (u, o) => { sent.push(JSON.parse(o.body)); return f(u, o); };
      const members = [{ file: "a.wiff", id: 1, sample: "S" }, { file: "a.wiff", id: 7, sample: "S" }];
      ctx.onmessage({ data: { id: ++id, op: "natlabels", members } }); await settle(); return sent.map(p => p.members)""")
    assert r == [[{"file": "a.wiff", "id": 1, "sample": "S"}, {"file": "a.wiff", "id": 7, "sample": "S"}]]


def test_the_early_tic_reaches_the_page_even_before_the_first_phase():
    # the engine hands the TIC out once: a big file gives it while the build has no phase yet
    r = run("""const said = []; ctx.postMessage = m => said.push(m);
      const replies = [{ phase: "", tic: { rt: [1, 2], tic: [5, 6] } }, { phase: "" }, { phase: "scans", done: 1, total: 4 }];
      ctx.get = async () => ({ json: async () => replies.shift() || {} });
      const stop = ctx.indexWatch(3, "a"); while (replies.length) await settle(); await settle(); stop();
      return said.map(m => [m.phase, m.frac, m.early_tic ? m.early_tic.y : null])""")
    assert r == [["open", 0, [5, 6]], ["scans", 0.25, None]]
