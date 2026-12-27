"""Pure parts of the Agilent .D loading (mzlab/web/agilent-d.js, run by node): which folder a file belongs to, the runs among the files of a loaded folder, and the names of the mzML."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "agilent-d.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def run(code):
    prelude = "global.plainName=require(%r).plainName;const a=require(%r);const F=(n,p)=>{const f=new File(['x'],n);Object.defineProperty(f,'webkitRelativePath',{value:p+n});return f};" % (str(JS.with_name("conversione.js")), str(JS))
    out = subprocess.run(["node", "-e", prelude + "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r))})()"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_a_file_knows_its_folder():
    r = run("[a.locate(F('MSScan.bin','top/x.D/AcqData/')), a.locate(F('acqmeth.txt','x.d/')), a.locate(F('a.mzML','top/')), a.locate(F('f','.D/'))]")
    assert r[0] == {"root": "top/x.D/", "name": "x.D", "rel": "AcqData/MSScan.bin"}
    assert r[1] == {"root": "x.d/", "name": "x.d", "rel": "acqmeth.txt"}
    assert r[2] is None and r[3] is None


def test_runs_are_grouped_and_the_other_files_pass():
    code = """(()=>{const fs=[F('MSScan.bin','t/a.D/AcqData/'),F('MSPeak.bin','t/a.D/AcqData/'),F('acqmeth.txt','t/a.D/'),F('TEMPBASE','t/a.D/'),F('x.mzML','t/'),
      F('MSScan.bin','t/b.D/AcqData/'),F('data.ms','t/c.D/')];const g=a.group(fs);
      return [g.rest.map(f=>f.name),g.runs.map(r=>[r.name,Object.keys(r.files).sort(),r.missing])]})()"""
    rest, runs = run(code)
    assert rest == ["x.mzML"]
    assert runs[0] == ["a.D", ["acqmeth", "peak", "scan"], []]
    assert runs[1] == ["b.D", ["scan"], ["AcqData/MSPeak.bin"]]
    assert runs[2] == ["c.D", ["datams"], []]


def test_a_folder_with_only_the_files_of_the_detectors_is_a_run():
    r = run("(()=>{const g=a.group([F('FID1A.ch','t/q.D/'),F('b.ch','t/')]);return [g.runs.map(r=>[r.name,Object.keys(r.files),r.missing]),g.rest.map(f=>f.name)]})()")
    assert r == [[["q.D", ["x:FID1A.ch"], []]], ["b.ch"]]


def test_the_xms_file_of_a_d_folder_is_the_run():
    r = run("(()=>{const g=a.group([F('q.d.xms','t/q.d/'),F('SampleInfo.xml','t/q.d/'),F('hystar.method','t/q.d/q.m/'),F('b.xms','t/')]);return [g.runs.length,g.rest.map(f=>f.name)]})()")
    assert r == [0, ["q.d.xms", "b.xms"]]


def test_a_folder_inside_one_of_its_name_is_the_run():
    """An archive x.D.zip extracted into a folder of its name gives x.D/x.D, with a small file of the system in the outer one."""
    code = """(()=>{const g=a.group([F('MSScan.bin','x.D/x.D/AcqData/'),F('MSPeak.bin','x.D/x.D/AcqData/'),F('desktop.ini','x.D/'),F('analysis.tdf','y.d/y.d/'),F('analysis.tdf_bin','y.d/y.d/')]);
      return [g.rest.map(f=>f.name),g.runs.map(r=>[r.root,Object.keys(r.files).sort(),r.missing])]})()"""
    assert run(code) == [[], [["x.D/x.D/", ["peak", "scan"], []], ["y.d/y.d/", ["tdf", "tdfbin"], []]]]


def test_a_gc_run_with_data_ms_on_top_and_only_contents_in_acqdata_is_a_run():
    # synthetic shape of a GC/MS .D copied without MSScan.bin: data.ms at the top, AcqData holds Contents.xml only
    code = """(()=>{const fs=[F('data.ms','x/s1.D/'),F('Contents.xml','x/s1.D/AcqData/'),F('acqmeth.txt','x/s1.D/'),F('checksum.xml','x/s1.D/'),F('GC.ini','x/s1.D/')];
      const g=a.group(fs);return g.runs.map(r=>[r.name,Object.keys(r.files).sort(),r.missing])})()"""
    assert run(code) == [["s1.D", ["acqmeth", "contents", "datams", "x:GC.ini", "x:checksum.xml"], []]]      # the reader keeps those two in the metadata


def test_chemstation_scan_sim_and_lc_msd_folders_are_runs():
    # synthetic shapes: a Scan/SIM GC/MS run (data.ms with dataSim.ms) and an LC/MSD run (MSD1.MS only); the files go to the engine under their names
    code = """(()=>{const fs=[F('data.ms','x/g.D/'),F('dataSim.ms','x/g.D/'),F('MSD1.MS','x/l.D/')];
      const g=a.group(fs);return g.runs.map(r=>[r.name,Object.keys(r.files).sort(),r.missing])})()"""
    assert run(code) == [["g.D", ["datams", "datasim"], []], ["l.D", ["msd"], []]]


def test_the_signals_of_an_lc_msd_run_and_its_method_go_to_the_engine():
    code = """(()=>{const fs=[F('MSD1.MS','x/l.D/'),F('MSD2.MS','x/l.D/'),F('ACQ.MS','x/l.D/ACQ.M/'),F('MSACQINF.REG','x/l.D/'),F('dad1.uv','x/l.D/'),F('dad1A.CH','x/l.D/'),F('old.ch','x/l.D/sub/'),F('MSD2.MS','x/only.D/')];
      const g=a.group(fs);return g.runs.map(r=>[r.name,Object.keys(r.files).sort(),r.missing])})()"""
    assert run(code) == [["l.D", ["msd", "msd2", "x:ACQ.M/ACQ.MS", "x:MSACQINF.REG", "x:dad1.uv", "x:dad1A.CH"], []], ["only.D", ["msd2"], []]]


def test_the_method_of_a_gc_triple_quadrupole_goes_to_the_engine():
    code = """(()=>{const d='x/q.D/AcqData/',fs=[F('MSScan.bin',d),F('MSPeak.bin',d),F('qqqacqmethod.xml',d+'Run one.M/'),F('acq.ctl',d+'Run one.M/')];
      return a.group(fs).runs.map(r=>[r.name,Object.keys(r.files).sort(),r.missing])})()"""
    assert run(code) == [["q.D", ["peak", "scan", "x:AcqData/Run one.M/qqqacqmethod.xml"], []]]


def test_a_folder_that_is_not_whole_lists_what_was_received_with_sizes():
    code = """(()=>{const mk=(n,p,k)=>{const f=new File([new Uint8Array(k)],n);Object.defineProperty(f,'webkitRelativePath',{value:p+n});return f};
      const g=a.group([mk('Contents.xml','x/s2.D/AcqData/',1200),mk('GC.ini','x/s2.D/',10)]);return [g.runs[0].missing,g.runs[0].found]})()"""
    missing, found = run(code)
    assert missing == ["AcqData/MSScan.bin", "AcqData/MSPeak.bin"]
    assert found == ["AcqData/Contents.xml (1.2 kB)", "GC.ini (10 B)"]


def test_the_name_of_the_mzml():
    r = run("[a.mzmlName({name:'x.D',root:'t/x.D/'},[]), a.mzmlName({name:'x.D',root:'t/s2/x.D/'},['x.mzML']), a.mzmlName({name:'x.D',root:'x.D/'},['X.mzML'])]")
    assert r == ["x.mzML", "x (s2).mzML", "x (1).mzML"]


def test_method_folders_are_held_not_ignored():
    code = """(()=>{const fs=[F('Acq.RTP.xml','t/Geosmin method for scan.m/'),F('7890Method.bin','t/Geosmin method for scan.m/'),F('.DS_Store','t/Geosmin method for scan.m/'),
      F('x.mzML','t/'),F('m.m','t/'),F('AcqMethod.xml','t/b.M/DaMethod/'),F('acqmeth.txt','t/a.D/')];const g=a.groupMethods(fs);
      return [g.rest.map(f=>f.name),g.methods.map(m=>[m.name,m.root,m.files.map(f=>f.name)])]})()"""
    rest, methods = run(code)
    assert rest == ["x.mzML", "m.m", "acqmeth.txt"]      # a lone «m.m» file is not a folder; the .D files are left to group()
    assert methods == [["Geosmin method for scan.m", "t/Geosmin method for scan.m/", ["Acq.RTP.xml", "7890Method.bin"]], ["b.M", "t/b.M/", ["AcqMethod.xml"]]]


def test_uppercase_d_folders_with_acqdata_are_runs():
    code = """(()=>{const fs=['MSScan.bin','MSPeak.bin'].map(n=>F(n,'Dichloromethane/dichloromethane.D/AcqData/')).concat([F('acqmeth.txt','Dichloromethane/dichloromethane.D/'),
      F('MSScan.bin','blank m6en3.D/ACQDATA/'),F('MSPeak.bin','blank m6en3.D/ACQDATA/')]);const g=a.group(fs);
      return [g.rest.length,g.runs.map(r=>[r.name,Object.keys(r.files).sort(),r.missing])]})()"""
    rest, runs = run(code)
    assert rest == 0
    assert runs == [["dichloromethane.D", ["acqmeth", "peak", "scan"], []], ["blank m6en3.D", ["peak", "scan"], []]]


def test_the_notice_of_a_folder_that_is_not_whole_names_the_one_missing_file():
    code = """(()=>{const k=ns=>{const r=a.group(ns.map(n=>F(n,'x/s.D/AcqData/'))).runs[0];return r.missing.length?a.lackKey(r):''};
      return [k(['MSPeak.bin','MSProfile.bin']),k(['MSScan.bin']),k(['Contents.xml']),k(['MSScan.bin','MSProfile.bin'])]})()"""
    # with a profile file the engine tells what is missing: it knows which scans need MSPeak.bin
    assert run(code) == ["err.file.agilentNoScan", "err.file.agilentNoPeaks", "err.file.notAgilentDList", ""]


def test_a_run_in_a_folder_that_lost_its_d():
    code = """(()=>{const g=a.group([F('MSScan.bin','t/QC 1/AcqData/'),F('MSPeak.bin','t/QC 1/AcqData/'),F('analysis.baf','t/b/'),F('Calibrator.ami','t/b/'),
      F('analysis.tdf','t/c/'),F('analysis.tdf_bin','t/c/'),F('x.mzML','t/'),F('analysis.baf','')]);
      return [g.rest.map(f=>f.name),g.runs.map(r=>[r.name,r.bruker,Object.keys(r.files).sort(),r.missing])]})()"""
    rest, runs = run(code)
    assert rest == ["x.mzML", "analysis.baf"]
    assert runs == [["QC 1.D", False, ["peak", "scan"], []], ["b.D", True, ["ami", "baf"], []], ["c.D", True, ["tdf", "tdfbin"], []]]


def test_a_chemstation_file_outside_a_d_folder():
    """A folder of any name with DATA.MS is a run; a .ms file is told by its first bytes from the text SIRIUS reads."""
    code = """(async()=>{const g=a.group([F('DATA.MS','t/QC/'),F('acqmeth.txt','t/QC/'),F('BLANK.MS','t/'),F('data.ms','')]);
      const b=(n,x)=>a.foreignMs(new File([new Uint8Array(x)],n));
      return [g.rest.map(f=>f.name),g.runs.map(r=>[r.name,r.root,Object.keys(r.files).sort(),r.missing]),
        await Promise.all([b('BLANK.MS',[1,0x32,0]),b('x.ms',[62,99]),b('x.ms',[]),b('a_data.ms',[]),b('x.txt',[0]),
          b('a.prm',[0x5a,0xa5]),b('a.prm',[80,114]),b('a.dat.asc',[86,101]),b('grid.asc',[110,99]),b('a.res',[0x11,0x47]),b('a.Result',[80,75]),b('a.result',[62,62])])]})()"""
    rest, runs, foreign = run(code)
    assert rest == ["BLANK.MS", "data.ms"]
    assert runs == [["QC.D", "t/QC/", ["acqmeth", "datams"], []]]
    assert foreign == [False, True, True, False, False] + [False, True, False, True, False, False, True]


def test_batch_log_orders_only_the_runs_beside_it():
    """Use the site's tableCells (quoted commas, embedded quotes), including a multiline field."""
    ordine = json.dumps(str(JS.with_name("ordine.js")))
    code = r"""(async()=>{
      global.tableCells=require('vm').runInNewContext(require('fs').readFileSync(ORDINE,'utf8')+'\ntableCells');
      const log=(body,path='outer/b.B/')=>({name:'BatchLog.csv',size:body.length,webkitRelativePath:path+'BatchLog.csv',
        arrayBuffer:async()=>new TextEncoder().encode(body)});
      const csv='\ufeff#,Name,"fILe nAme"\r\n1,"a, ""b""\nline",C:\\dir\\THREE.D\r\n2,,outside.d\n3,,"dir/two,2.d"\n4,,three.d';
      const runs=['one.d','two,2.d','other.d','three.d','unlisted.d'].map(name=>({name,
        root:(name==='other.d'?'outer/c.b/':'outer/b.B/')+name+'/'}));
      const order=await a.batchOrder(runs,[log(csv)]);
      const manual=['old','one','three','other','two'], after=a.batchRows(manual,['old','three'],[['three','missing','two','one']]);
      const fallback=await a.batchOrder(runs,[log('#,File Name\n'),log('missing header\n1,one.d')]);
      return [runs.map(r=>r.name),order.length,after,fallback];
    })()""".replace("ORDINE", ordine)
    assert run(code) == [["three.d", "two,2.d", "other.d", "one.d", "unlisted.d"], 1,
                         ["old", "two", "three", "other", "one"], []]


def test_batch_log_desktop_and_size_limit():
    code = r"""(async()=>{
      const calls=[], log={name:'BatchLog.csv',type:'application/x-mzlab-file;id=2',webkitRelativePath:'B.b/BatchLog.csv'};
      global.window={MZLAB_RUST_READY:{rpc:async m=>{calls.push([m.op,m.blob.type]);return {info:'["Y.d","x.d"]'}}}};
      const runs=['x.d','y.d'].map(name=>({name,root:'B.b/'+name+'/'}));
      const tooBig=await a.batchOrder(runs,[{...log,size:2097153}]);
      await a.batchOrder(runs,[{...log,size:2097152}]);
      return [tooBig,calls,runs.map(r=>r.name)];
    })()"""
    assert run(code) == [[], [["lr_agilent_batch", "application/x-mzlab-file;id=2"]], ["y.d", "x.d"]]
