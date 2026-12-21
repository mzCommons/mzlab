"""Header calculator (mzlab/web/calcola.js): results with 4 decimals, the tape line, and how the answer of the reader (read/1, Rust) becomes what the
calculator shows. The grammar and the values are tested in Rust: crates/mzlab-core/src/textread/tests.rs (the cases of this file before the move)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "calcola.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

# fetch stand-in: the answer of api/read is the one each test hands in; I18N.t returns the key
PRELUDE = f"""global.I18N={{t:k=>k}};const c=require({str(JS)!r});
const say=a=>{{global.fetch=async()=>({{json:async()=>a}})}};"""


def run(code):
    out = subprocess.run(["node", "-e", PRELUDE + "(async()=>{" + code + "})()"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_results_and_the_tape_line():
    assert run("console.log(JSON.stringify([c.calcFmt(364.4-194.2),c.calcFmt(1/3),c.calcFmt(-0.00001),c.calcFmt(1234567.5),c.calcFmt(2),c.calcFmt(Infinity)]))") == ["170.2", "0.3333", "0", "1234567.5", "2", ""]
    assert run("console.log(JSON.stringify([c.calcPretty('364,4-194,2'),c.calcPretty('5x3'),c.calcPretty('8/2'),c.calcPretty('-3+5')]))") == ["364,4 − 194,2", "5 × 3", "8 ÷ 2", "-3 + 5"]


def test_the_answer_of_the_reader_becomes_a_calculation_a_formula_or_nothing():
    got = run("""const out=[];
      say({readings:[{kind:'expr',value:170.2}]});out.push(await c.calcRead('364.4-194.2'));
      say({readings:[{kind:'number',value:1.5}]});out.push(await c.calcRead('1,5'));
      say({readings:[{kind:'formula'}]});out.push(await c.calcRead('C9H8O4'));
      say({readings:[],error:{key:'err.read.exprUnfinished'}});out.push(await c.calcRead('('));
      say({readings:[],error:{key:'err.read.divZero'}});out.push(await c.calcRead('1/0'));
      say({readings:[],error:{key:'err.read.exprClose'}});out.push(await c.calcRead('1+2)'));
      say({readings:[],error:{key:'err.read.notWanted'}});out.push(await c.calcRead('m/z 305.12'));
      say({readings:[],error:{key:'err.formula.element'}});out.push(await c.calcRead('C6H12Zz6'));
      out.push(await c.calcRead('  '));
      global.fetch=async()=>{throw new Error('offline')};out.push(await c.calcRead('2+2'));
      console.log(JSON.stringify(out))""")
    assert got == [
        {"kind": "expr", "v": 170.2}, {"kind": "expr", "v": 1.5}, {"kind": "formula"},
        {"kind": "expr", "err": ""}, {"kind": "expr", "err": "calc.err.divZero"}, {"kind": "expr", "err": "calc.err.closeParen"},
        {"kind": "formula"}, {"kind": "formula"}, {"kind": "none"}, {"kind": "none"},
    ]


def test_the_request_asks_only_for_what_the_field_takes_and_carries_ans():
    sent = run("let b;global.fetch=async(u,o)=>{b=JSON.parse(o.body);return {json:async()=>({readings:[]})}};await c.calcRead('Ans*2',170.2);console.log(JSON.stringify(b))")
    assert sent == {"text": "Ans*2", "ans": 170.2, "want": ["expr", "number", "formula"]}
