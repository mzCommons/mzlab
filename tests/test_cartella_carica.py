"""Pure parts of the folder loading (mzlab/web/cartella-carica.js, run by node): folder of a file, compatible files, wiff pairing inside the same
folder, equal names in different folders and the recursive reading of dropped entries (simulated, in batches)."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "cartella-carica.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def run(code):
    prelude = "const c=require(%r);const F=(n,p)=>{const f=new File(['x'],n);if(p!==undefined)Object.defineProperty(f,'webkitRelativePath',{value:p+n});return f};" % str(JS)
    out = subprocess.run(["node", "-e", prelude + "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r))})()"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_dir_of_a_file_chosen_alone_and_of_a_folder():
    assert run("[c.dir(F('a.mzML')), c.dir(F('a.mzML','top/sub/'))]") == ["", "top/sub/"]


def test_split_keeps_compatible_files_and_counts_the_others():
    r = run("(()=>{const s=c.split([F('a.mzML','t/'),F('b.dam','t/'),F('c.wiff','t/'),F('c.wiff.scan','t/'),F('d.raw','t/'),F('notes.txt','t/'),F('e.d','t/'),F('.hid.mzML','t/'),F('x.mzML','t/.cache/')]);return [s.ok.map(f=>f.name),s.ignored.length]})()")
    assert r == [["a.mzML", "b.dam", "c.wiff", "c.wiff.scan", "d.raw"], 3]   # notes.txt is a tool by-product: not counted

def test_a_folder_keeps_every_single_file_format_of_the_readers():
    """Run formats open from folders. Text spectra next to a run only open when chosen explicitly."""
    table = (JS.parent / "lettori-famiglie.js").read_text(encoding="utf-8")
    exts = {e for m in re.findall(r"soloModulo: \[([^\]]*)\]", table) for e in re.findall(r'"(\.[\w.]+)"', m)} - {".d", ".meth"}
    text = {".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt"}
    assert text <= exts
    files = ",".join(f"F('a{e}','t/')" for e in sorted(text))
    assert run(f"c.split([{files}]).ok.map(f=>f.name)") == []
    exts -= text
    assert {".mzpeak", ".mzdata.xml", ".mzmlb", ".lcd"} <= exts, exts
    files = ",".join(f"F('a{e}','t/')" for e in sorted(exts))
    assert run(f"c.split([{files}]).ignored.map(f=>f.name)") == []


def test_tool_byproducts_are_skipped_silently():
    r = run("(()=>{const s=c.split([F('a.mzML','t/'),F('x.log','t/'),F('x.txt','t/'),F('f.pdf','t/')]);return [s.ok.map(f=>f.name),s.ignored.map(f=>f.name)]})()")
    assert r == [["a.mzML"], ["f.pdf"]]


def test_wiff_pairs_only_inside_the_same_folder():
    r = run("(()=>{const k=(n,p)=>c.pairKey(F(n,p),n.replace(/\\.wiff(\\.scan)?$/i,''));return [k('S.wiff','a/')===k('S.wiff.scan','a/'),k('S.wiff','a/')===k('S.wiff.scan','b/'),k('S.wiff')===k('s.WIFF.scan')]})()")
    assert r == [True, False, True]


def test_equal_names_in_different_folders_are_told_apart_and_wiff_keeps_its_name():
    r = run("(()=>{const o=c.uniqueNames([F('s.mzML','t/a/'),F('s.mzML','t/b/'),F('s.mzML','t/c/'),F('w.wiff','t/a/'),F('w.wiff','t/b/')]);return [o.map(f=>f.name),o.map(c.dir)]})()")
    assert r[0] == ["s.mzML", "s (b).mzML", "s (c).mzML", "w.wiff", "w.wiff"]
    assert r[1] == ["t/a/", "t/b/", "t/c/", "t/a/", "t/b/"]
    assert run("c.uniqueNames([F('s.mzML','t/')],['S.mzML']).map(f=>f.name)") == ["s (t).mzML"]
    # an extension of two parts stays whole: the file is still one of a known format
    twice = [f"F('s{e}','t/{d}/')" for e in (".mzML.gz", ".mzdata.xml") for d in "ab"]
    assert run(f"c.uniqueNames([{','.join(twice)}]).map(f=>f.name)") == ["s.mzML.gz", "s (b).mzML.gz", "s.mzdata.xml", "s (b).mzdata.xml"]


FAKE = """
const file=n=>({isFile:true,isDirectory:false,name:n,file:ok=>ok(new File(['x'],n))});
const dirE=(n,kids,batch=2)=>({isFile:false,isDirectory:true,name:n,createReader(){let i=0;return{readEntries(ok){const b=kids.slice(i,i+batch);i+=batch;ok(b)}}}});
const root=dirE('lab',[file('a.mzML'),file('b.txt'),dirE('sub',[file('c.mzML'),file('d.dam'),file('e.wiff'),dirE('.git',[file('x.mzML')])]),file('f.mzML')]);
"""


def test_dropped_folder_is_read_recursively_in_batches():
    r = run("(async()=>{" + FAKE + "const seen=[];const fs=await c.readEntries([root],n=>seen.push(n));"
            "const dt={items:[{kind:'file',webkitGetAsEntry:()=>root}]},no={items:[{kind:'file',webkitGetAsEntry:()=>file('z.mzML')}]};"
            "return [fs.map(f=>c.dir(f)+f.name),seen.length,!!c.entriesOf(dt),c.entriesOf(no)]})()")
    assert r[0] == ["lab/a.mzML", "lab/b.txt", "lab/sub/c.mzML", "lab/sub/d.dam", "lab/sub/e.wiff", "lab/f.mzML"]
    assert r[1] == 6 and r[2] is True and r[3] is None


SLOW = """
let live=0,peak=0;
const slow=(n,ms)=>({isFile:true,isDirectory:false,name:n,file:ok=>{live++;peak=Math.max(peak,live);setTimeout(()=>{live--;ok(new File(['x'],n))},ms)}});
"""


def test_parallel_reading_keeps_the_walk_order_and_caps_the_calls_in_flight():
    # the first files answer last: the result must still be in walk order (uniqueNames gives the plain name to the first of two equal names)
    r = run("(async()=>{" + SLOW + "const kids=[];for(let i=0;i<60;i++)kids.push(slow('f'+String(i).padStart(2,'0')+'.mzML',60-i));"
            "const sub=(n,k)=>({isFile:false,isDirectory:true,name:n,createReader(){let i=0;return{readEntries(ok){ok(i++?[]:k)}}}});"
            "const root=sub('lab',[sub('a',[slow('s.mzML',30)]),sub('b',[slow('s.mzML',1)]),...kids]);"
            "const t=Date.now();const fs=await c.readEntries([root]);"
            "return [fs.map(f=>c.dir(f)+f.name),peak,Date.now()-t]})()")
    want = ["lab/a/s.mzML", "lab/b/s.mzML"] + [f"lab/f{i:02d}.mzML" for i in range(60)]
    assert r[0] == want
    assert 2 < r[1] <= 16
    assert r[2] < 60 * 31 / 2        # sequential would take ~1.9 s


def test_one_unreadable_entry_still_rejects_the_whole_walk():
    r = run("(async()=>{const bad={isFile:true,isDirectory:false,name:'bad.mzML',file:(ok,ko)=>ko(new Error('boom'))};"
            "const root={isFile:false,isDirectory:true,name:'lab',createReader(){let i=0;return{readEntries(ok){ok(i++?[]:[{isFile:true,isDirectory:false,name:'a.mzML',file:ok=>ok(new File(['x'],'a.mzML'))},bad])}}}};"
            "try{await c.readEntries([root]);return 'ok'}catch(x){return x.message}})()")
    assert r == "boom"


STUB = "const stub=(n,p,id,size)=>{const f=new File([],n,{type:'mzlab/'+id});Object.defineProperty(f,'size',{value:size});if(p)Object.defineProperty(f,'webkitRelativePath',{value:p+n});return f};"


def test_a_file_of_the_desktop_app_keeps_its_number_and_size_when_it_is_renamed():
    r = run("(()=>{" + STUB + "const o=c.uniqueNames([stub('s.mzML','lab/a/',3,700),stub('s.mzML','lab/b/',4,900)]);return o.map(f=>[f.name,f.type,f.size,c.dir(f)])})()")
    assert r == [["s.mzML", "mzlab/3", 700, "lab/a/"], ["s (b).mzML", "mzlab/4", 900, "lab/b/"]]


def test_give_groups_the_datasets_of_a_mixed_list_and_leaves_loose_files_alone():
    """What the desktop app hands over after a drop of a .D folder, a Waters .raw folder and a loose file: one run each, not their single files."""
    code = STUB + r"""
      const got=[]; global.I18N={t:k=>k}; global.ST={files:[]}; global.givenRows=async()=>new Map(); global.document={getElementById:()=>null}; global.AVVIO=undefined;
      global.upload=async(fs,into)=>{got.push([fs.map(f=>f.name),into])};
      const runs=(re,ext)=>fs=>{const by=new Map(),rest=[];for(const f of fs){const m=re.exec(c.dir(f));if(!m){rest.push(f);continue}by.set(m[1],[...(by.get(m[1])||[]),f])}return{runs:[...by].map(([n,l])=>({n,l})),rest}};
      const mzml=rs=>rs.map(x=>new File(['x'],x.n+'.mzML'));
      global.WatersRaw={group:runs(/([^/]+)\.raw\//i),toMzml:async r=>mzml(r)}; global.AgilentD={group:runs(/([^/]+)\.d\//i),toMzml:async r=>mzml(r),groupMethods:rest=>({methods:[],rest}),foreignMs:async()=>false,held:[]};
      await c.give([stub('loose.mzML','',1,5),stub('MSScan.bin','A.D/AcqData/',2,5),stub('MSPeak.bin','A.D/AcqData/',3,5),stub('_FUNC001.DAT','W.raw/',4,5)],'data');
      await c.give([],'data');
      return got"""
    assert run("(async()=>{" + code + "})()") == [[["loose.mzML"], "data"], [["A.mzML", "W.mzML"], None]]


def test_a_folder_opens_by_path_whatever_the_order_of_the_disk():
    """The browser lists a folder in the order of the disk: files and vendor folders go on by path, 2 before 10, and the second name of a repeated file follows that order."""
    web = str(JS.parent)
    stubs = """global.naturalCmp=require(W+'/ordine.js').naturalCmp;global.plainName=require(W+'/conversione.js').plainName;global.I18N={t:k=>k};global.document={getElementById:()=>null};global.ST={files:[]};
      global.givenRows=async()=>new Map();global.WatersRaw={...require(W+'/waters-raw.js'),toMzml:async l=>l};global.AgilentD={...require(W+'/agilent-d.js'),toMzml:async l=>l};"""
    code = "(async()=>{const W=" + json.dumps(web) + ";" + stubs + """let got;global.upload=async l=>{got=l.map(x=>x.name)};
      const runs=n=>[F('MSScan.bin','t/'+n+'.d/AcqData/'),F('MSPeak.bin','t/'+n+'.d/AcqData/')],raw=n=>F('_FUNC001.DAT','t/'+n+'.raw/');
      await c.load([F('s10.mzML','t/'),...runs('r10'),raw('w3'),F('a.mzML','t/z/'),F('s2.mzML','t/'),...runs('r9'),raw('w1'),F('a.mzML','t/b/'),F('s1.mzML','t/')],'t');return got})()"""
    assert run(code) == ["a.mzML", "s1.mzML", "s2.mzML", "s10.mzML", "a (z).mzML", "r9.d", "r10.d", "w1.raw", "w3.raw"]


def test_converted_copies_of_a_folder_are_left_out_only_beside_their_originals():
    code = """(()=>{const F=(n,d)=>c.setDir(new File([],n),d);
      const l=[F('a.raw','x/'),F('a.mzML','x/mzML/'),F('b.wiff','x/'),F('b.mzML','x/'),F('c.mzML','x/mzML/'),F('a.mzML','other/'),F('s1.mzML.gz','y/mzml profile/'),F('e.mzXML','x/out/'),F('e.lcd','x/'),F('a_cent.mzML','x/mzML/')];
      return [...c.copies(l,[{name:'s1.d',root:'y/raw/s1.d/'}])].map(f=>c.dir(f)+f.name)})()"""
    assert run(code) == ["x/mzML/a.mzML", "x/b.mzML", "y/mzml profile/s1.mzML.gz", "x/out/e.mzXML"]
