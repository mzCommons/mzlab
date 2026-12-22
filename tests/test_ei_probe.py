"""When a file is seen as EI (mzlab/web/amdis-azione.js, EI_FILES): an answer older than the index must not be the last one.

The script runs in Node with a `J` whose answers the test lets go one at a time, so an index step can arrive while a request is on its way."""
import json
import subprocess
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "mzlab/web/amdis-azione.js"

HARNESS = """
const fs = require("fs"), vm = require("vm");
const open = [], on = [];
let asked = 0;
const E = { files: [{ k: 0, file: "a.mzML" }] };
const ctx = { console, Map, Set, E, AZIONI: { register() {} }, fileBase: n => String(n).split("#")[0], addEventListener: (_, f) => on.push(f),
  J: () => { asked++; return new Promise((ok, no) => open.push({ ok, no })); } };
ctx.window = ctx;
vm.createContext(ctx); vm.runInContext(fs.readFileSync(process.argv[1], "utf8"), ctx);
const settle = () => new Promise(r => setTimeout(r, 5));
const index = name => on.forEach(f => f({ detail: { name } }));
const EI = { filters: [{ key: "+ c EI Full ms [40-400]" }] }, ESI = { filters: [{ key: "+ c ESI Full ms [40-400]" }] }, EMPTY = { filters: [] };
const answer = async j => { open.shift().ok(j); await settle(); };
const any = () => ctx.EI_FILES.any();
"""


def run(body):
    js = HARNESS + "(async()=>{" + body + "})().then(r=>{console.log(JSON.stringify(r));process.exit(0)},e=>{console.error(e);process.exit(1)})"
    p = subprocess.run(["node", "-e", js, str(SCRIPT)], capture_output=True, text=True, timeout=60)
    assert p.returncode == 0, p.stderr
    return json.loads(p.stdout)


def test_the_last_index_step_during_a_request_is_not_lost():
    assert run("""any(); index("a.mzML"); await answer(EMPTY); await answer(EI); return [any(), asked, open.length]""") == [True, 2, 0]


def test_a_request_that_fails_during_the_index_is_made_again():
    assert run("""any(); index("a.mzML"); open.shift().no(new Error("no index")); await settle(); await answer(EI); return [any(), asked]""") == [True, 2]


def test_an_empty_answer_with_no_index_step_waits_for_the_next_one():
    assert run("""any(); await answer(EMPTY); const n = asked; index("a.mzML"); await answer(EI); return [n, any(), asked]""") == [1, True, 2]


def test_a_good_answer_is_not_asked_again():
    assert run("""any(); index("a.mzML"); index("b.mzML"); await answer(ESI); index("b.mzML"); return [any(), asked, open.length]""") == [False, 1, 0]


def test_a_file_that_changed_place_is_asked_at_its_new_place():
    assert run("""any(); E.files = [{ k: 0, file: "b.mzML", vis: false }, { k: 1, file: "a.mzML" }]; index("b.mzML"); await answer(ESI); await answer(EI);
      return [any(), asked]""") == [True, 2]


def test_the_answer_of_a_removed_file_is_not_given_to_a_new_one_with_the_same_name():
    assert run("""any(); E.files[0].gone = true; index("a.mzML"); E.files = [{ k: 0, file: "a.mzML" }]; any(); await answer(EI); const old = any();
      await answer(ESI); return [old, any(), asked]""") == [False, False, 2]


def test_a_header_that_cannot_be_read_yet_leaves_the_file_unknown():
    assert run("""any(); await answer({ filters: [{ key: "ms1" }] }); index("a.mzML"); open.shift().no(new Error("busy")); await settle();
      await answer({ filters: [{ key: "ms1" }] }); await answer({ ei: true }); return [any(), asked, open.length]""") == [True, 4, 0]
