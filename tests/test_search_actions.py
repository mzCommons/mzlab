"""Row actions of the search box (mzlab/web/search-actions.js): the text line of an ion, the TSV of a group, and the pinned searches (limit, order, storage)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "search-actions.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

# stand-ins: a storage in memory, I18N that returns the key, a document whose element turns html into its text
PRELUDE = """const mem={};global.localStorage={getItem:k=>(k in mem?mem[k]:null),setItem:(k,v)=>{mem[k]=String(v)}};global.I18N={t:k=>k};
global.document={createElement:()=>({set innerHTML(h){this.textContent=h.replace(/<[^>]*>/g,'')}}),getElementById:()=>null};
const fs=require('fs');const S=new Function('window',fs.readFileSync(%r,'utf8')+';return SEARCHACT')({});""" % str(JS)


def run(code):
    out = subprocess.run(["node", "-e", PRELUDE + code], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_the_text_line_of_an_ion_has_formula_adduct_and_mz():
    got = run("""const ion=(mz)=>({kind:'ion',values:{formula:'C9H8O4',adduct:'[M-H]-',mz}});
      console.log(JSON.stringify([S.line(ion(179.0350)),S.line(ion(179)),S.line({kind:'loss',values:{formula:'H2O'}}),S.line({kind:'xic',action:{args:{mz:300}}})]))""")
    assert got == ["C9H8O4 [M-H]- 179.0350", "C9H8O4 [M-H]- 179", "", ""]      # a whole number is a low-resolution row: not padded with decimals


def test_a_group_as_tsv_has_a_header_and_only_compound_rows():
    got = run("""const rows=[{raw:{kind:'ion',values:{formula:'C9H8O4',adduct:'[M-H]-',mz:179.035}},html:'<b>C9H8O4</b>\\t[M-H]-',detail:'0.4 ppm'},
      {raw:{kind:'adduct',values:{name:'[M+Na]+',mz:22.9892}},html:'[M+Na]+',detail:''},{raw:{kind:'xic',action:{args:{mz:5}}},html:'Extract',detail:''},{html:'a command'}];
      console.log(JSON.stringify([S.tsv(rows).split('\\n'),S.copyable(rows),S.copyable(rows.slice(2))]))""")
    lines, ok, no = got
    assert lines[0] == "kind\tname\tformula\tadduct\tm/z\tdetail" and len(lines) == 3 and all(len(x.split("\t")) == 6 for x in lines)
    assert lines[1] == "ion\tC9H8O4 [M-H]-\tC9H8O4\t[M-H]-\t179.035\t0.4 ppm"          # the tab inside a cell became a space
    assert ok is True and no is False


def test_pins_toggle_keep_their_order_and_stop_at_ten():
    got = run("""const out=[];out.push(S.toggle(' 18 '),S.toggle('63.04'),S.toggle('18'));out.push(S.pins());
      for(let i=0;i<12;i++)S.toggle('q'+i);out.push(S.pins().length,S.toggle('late'),S.toggle(''));console.log(JSON.stringify(out))""")
    assert got[:3] == [True, True, False] and got[3] == ["63.04"] and got[4] == 10 and got[5:] == [False, False]


def test_a_pin_moves_up_and_down_and_its_actions_follow_its_place():
    got = run("""S.toggle('a');S.toggle('b');S.toggle('c');let redone=0;const ids=q=>S.forPin({pin:q},()=>{redone++},()=>{}).map(x=>x.id);
      const first=ids('a'),mid=ids('b'),last=ids('c');S.forPin({pin:'c'},()=>{},()=>{}).find(x=>x.id==='pin-up').run();
      const afterUp=S.pins();S.forPin({pin:'a'},()=>{},()=>{}).find(x=>x.id==='pin-del').run();
      console.log(JSON.stringify([first,mid,last,afterUp,S.pins(),S.forPin({pin:'b'},()=>{},()=>{}).every(x=>x.stay)]))""")
    assert got[0] == ["pin-use", "pin-down", "pin-del"] and got[1] == ["pin-use", "pin-up", "pin-down", "pin-del"] and got[2] == ["pin-use", "pin-up", "pin-del"]
    assert got[3] == ["a", "c", "b"] and got[4] == ["c", "b"] and got[5] is True
