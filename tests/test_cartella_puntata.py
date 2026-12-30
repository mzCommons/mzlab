"""Pure parts of the remembered folder (mzlab/web/cartella-puntata.js, run by node): the kinds of file, the recursive list of a (fake) directory handle
with hidden folders skipped, and the pairing of .wiff with its .wiff.scan."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "cartella-puntata.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def run(code):
    prelude = "global.plainName=require(%r).plainName;const c=require(%r);" % (str(JS.with_name("conversione.js")), str(JS)) + """
const fileH=n=>({kind:'file',name:n});
const dirH=(n,kids)=>({kind:'directory',name:n,async*entries(){for(const k of kids)yield [k.name,k]}});
"""
    out = subprocess.run(["node", "-e", prelude + "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r))})()"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_kinds_of_file():
    names = ["a.mzML", "b.RAW", "c.wiff", "m.dam", "m.LCM", "l.msp", "l.mgf", "l.mzlib", "t.csv", "t.tsv", "r.txt", "x.json", "d.pdf", "c.wiff.scan"]
    r = run("%s.map(n=>c.kindOf(n))" % json.dumps(names))
    assert r == ["data", "data", "data", "method", "method", "library", "library", "library", "table", "table", None, None, None, None]


def test_reader_families_list_runs_without_opening_them():
    # The same module as the page, including native SCIEX companions and method files.
    names = ["a.mzXML", "b.CDF", "c.nc", "d.mzML.gz", "e.mzXML.gz", "f.mzData", "g.mzMLb",
             "h.mz5", "i.mzpeak", "j.LCD", "k.qgd", "l.RAW", "m.wiff", "n.mzML", "o.mea.gz"]
    r = run("""(async()=>{
      global.window={};
      const src=require('fs').readFileSync(%s,'utf8');
      await import('data:text/javascript,'+encodeURIComponent(src));
      const key=require.resolve(%s);delete require.cache[key];const folder=require(key);
      const root=dirH('r',%s.map(fileH));
      const items=await folder.collect(root);
      return ['data','library'].map(k=>items.filter(x=>x.kind===k).map(x=>x.name));
    })()""" % (json.dumps(str(JS.with_name("lettori-famiglie.js"))), json.dumps(str(JS)),
               json.dumps(names + ["a.mgf", "b.msp", "m.wiff.scan", "bad.d", "m.meth", "x.cdf.txt"])))
    assert r == [names, ["a.mgf", "b.msp"]]


def test_collect_is_recursive_skips_hidden_and_keeps_scan_companions():
    r = run("""(async()=>{const root=dirH('r',[fileH('a.mzML'),fileH('note.txt'),dirH('sub',[fileH('w.wiff'),fileH('w.wiff.scan'),fileH('m.dam'),dirH('.git',[fileH('x.mzML')])]),dirH('.cache',[fileH('y.mzML')])]);
      const it=await c.collect(root);return [it.map(x=>x.path+':'+x.kind),c.visible(it).map(x=>x.path)]})()""")
    assert r[0] == ["a.mzML:data", "sub/w.wiff:data", "sub/w.wiff.scan:scan", "sub/m.dam:method"]
    assert r[1] == ["a.mzML", "sub/w.wiff", "sub/m.dam"]


def test_scan_pairs_only_in_the_same_folder():
    r = run("""(async()=>{const root=dirH('r',[dirH('a',[fileH('S.wiff')]),dirH('b',[fileH('s.wiff.scan')])]);
      const it=await c.collect(root);const w=it.find(x=>x.kind==='data');return [c.pairScans(it,w),c.visible(it).length]})()""")
    assert r == [[], 2]


def test_the_spectra_of_an_openlab_injection_go_with_it_and_a_jcamp_text_is_no_run():
    r = run("""(async()=>{global.window={LETTORI_FAM:{agilent:{ext:['.dx']}}};global.AgilentD={foreignMs:async f=>await f.slice(0,2).text()!=='PK'};
      const key=require.resolve(%s);delete require.cache[key];const c=require(key),dx=(n,b)=>({...fileH(n),getFile:async()=>new File([b],n)});
      const root=dirH('r.sirslt',[dx('R.dx','PK..'),dx('grid.dx','object 1'),fileH('R.MSPeak.bin'),fileH('R.MSScan.bin'),fileH('MSScan.bin')]);
      const it=await c.collect(root),w=it.find(x=>x.name==='R.dx');return [c.pairScans(it,w).map(x=>x.name),c.visible(it).map(x=>x.name)]})()""" % json.dumps(str(JS)))
    assert r == [["R.MSScan.bin", "R.MSPeak.bin"], ["R.dx"]]


def test_desktop_side_lists_through_the_native_commands_and_opens_a_stub_file():
    desk = JS.with_name("cartella-puntata-desktop.js")
    code = """(async()=>{
      const calls=[];global.window={MZLAB_DESKTOP:true,__TAURI__:{core:{invoke:async(c,a)=>{calls.push(c);
        if(c==='data_get_dir')return 'lab'; if(c==='data_list')return [{path:'sub/a.mzML',name:'a.mzML',dir:'sub/',kind:'data',size:7,mtime:5}];
        if(c==='data_register')return {id:3,name:'a.mzML',size:7}; }}}};
      global.document={hidden:false};
      const d=require(%r);const S={items:[],stats:new Map(),opened:new Set(),name:'',perm:'none'};let drawn=0;
      await d.start(S,()=>drawn++);const f=await d.fileOf(S.items[0]);
      clearInterval(setInterval(()=>{},1));
      return [d.available(),S.name,S.items.length,S.stats.get('sub/a.mzML').size,drawn>0,f.type,f.size,f.name,calls]})()""" % str(desk)
    out = subprocess.run(["node", "-e", "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r));process.exit(0)})()"], check=True, capture_output=True, encoding="utf-8").stdout
    r = json.loads(out)
    assert r[:8] == [True, "lab", 1, 7, True, "application/x-mzlab-file;id=3", 7, "a.mzML"]
    assert r[8] == ["data_get_dir", "data_list", "data_register"]


def test_a_folder_chosen_while_the_saved_one_is_read_stays():
    """At a slow start the read of the saved folder ended after the choice and put «no folder» in its place: the list stayed empty."""
    code = """
const c=require(%r);
(async()=>{
  const h={name:'chosen',queryPermission:async()=>'granted',async*entries(){yield ['a.mzML',{kind:'file',getFile:async()=>({size:1,lastModified:1})}]}};
  global.window=global;global.document={hidden:false,getElementById:()=>null};
  global.CAPACITA={ha:()=>true};global.showDirectoryPicker=async()=>h;
  await Promise.all([c.start(),c.choose()]);          // start waits for the database, the choice does not
  console.log(JSON.stringify([c.state.handle===h,c.state.name,c.state.items.map(x=>x.name)]));process.exit(0);
})()""" % str(JS)
    out = subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8").stdout
    assert json.loads(out) == [True, "chosen", ["a.mzML"]]


def test_desktop_side_opens_a_folder_dataset_as_all_its_files():
    desk = JS.with_name("cartella-puntata-desktop.js")
    code = """(async()=>{
      const dirs=new WeakMap();global.CartCarica={dir:f=>dirs.get(f)??f.rel,setDir:(f,d)=>{dirs.set(f,d);return f}};global.I18N={err:e=>({message:e.error_key})};let answer;
      global.window={MZLAB_DESKTOP:true,MZLAB_TOFILE:f=>({name:f.name.split('/').pop(),rel:f.name.split('/').slice(0,-1).join('/')+'/'}),__TAURI__:{core:{invoke:async(c,a)=>c+':'+a.path==='data_register_folder:sub/r.D'?answer:null}}};
      const d=require(%r),x={path:'sub/r.D',name:'r.D',dir:'sub/',bundle:'d'};
      answer=[{id:1,name:'r.D/AcqData/MSScan.bin',size:3},{id:2,name:'r.D/GC.ini',size:4}];const ok=(await d.filesOf(x)).map(f=>CartCarica.dir(f)+f.name);
      answer=[{id:0,name:'r.D',size:0,err:JSON.stringify({error_key:'gone'})}];const bad=await d.filesOf(x).then(()=>'opened',e=>e.message);
      return [ok,bad]})()""" % str(desk)
    out = subprocess.run(["node", "-e", "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r));process.exit(0)})()"], check=True, capture_output=True, encoding="utf-8").stdout
    assert json.loads(out) == [["sub/r.D/AcqData/MSScan.bin", "sub/r.D/GC.ini"], "gone"]


def test_the_app_takes_every_packed_run_as_it_is():
    """`moduliToNat` (shell.js) gives the native side of the app the files of these endings; one left out would ask for the page's own inflate, which the app has not."""
    src = JS.with_name("lettori-famiglie.js").as_uri()
    out = subprocess.run(["node", "--input-type=module", "-e", f"globalThis.window={{}};await import({src!r});console.log(JSON.stringify(Object.values(window.LETTORI_FAM).flatMap(f=>f.soloModulo).filter(e=>e.endsWith('.gz'))))"],
                         check=True, capture_output=True, encoding="utf-8").stdout
    assert sorted(json.loads(out)) == [".mea.gz", ".mzml.gz", ".mzxml.gz"]
