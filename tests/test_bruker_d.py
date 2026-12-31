"""A Bruker .d folder among the files (mzlab/web/agilent-d.js `group`, lettori-famiglie.js, run by node): the members tell Bruker from Agilent, never the extension."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def run(code):
    prelude = "global.plainName=require(%r).plainName;const a=require(%r);const F=(n,p)=>{const f=new File(['x'],n);Object.defineProperty(f,'webkitRelativePath',{value:p+n});return f};" % (str(WEB / "conversione.js"), str(WEB / "agilent-d.js"))
    out = subprocess.run(["node", "-e", prelude + "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r))})()"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_a_bruker_folder_is_a_bruker_run_not_a_broken_agilent_one():
    code = """(()=>{const fs=['analysis.tdf','analysis.tdf_bin','analysis.tdf-wal','chromatography-data.sqlite'].map(n=>F(n,'t/s1.d/')).concat([F('analysis.tsf','t/m.d/')]);
      const g=a.group(fs);return g.runs.map(r=>[r.name,r.bruker,Object.keys(r.files).sort(),r.missing])})()"""
    runs = run(code)
    assert runs[0] == ["s1.d", True, ["lc", "tdf", "tdfbin", "tdfwal"], []]
    assert runs[1] == ["m.d", True, ["tsf"], ["analysis.tsf_bin"]]


def test_a_bin_without_its_database_is_a_bruker_run_that_names_it():
    code = """(()=>a.group([F('analysis.tsf_bin','t/t.d/'),F('analysis.tdf_bin','t/u.d/')]).runs.map(r=>[r.name,r.bruker,r.missing]))()"""
    assert run(code) == [["t.d", True, ["analysis.tsf"]], ["u.d", True, ["analysis.tdf"]]]


def test_an_agilent_folder_is_not_bruker():
    code = """(()=>{const fs=[F('MSScan.bin','t/a.D/AcqData/'),F('MSPeak.bin','t/a.D/AcqData/')];return a.group(fs).runs.map(r=>[r.bruker,r.missing])})()"""
    assert run(code) == [[False, []]]


def test_a_baf_folder_is_a_bruker_run_with_its_recalibration():
    code = """(()=>a.group(['analysis.baf','analysis.baf_idx','Calibrator.ami','fid'].map(n=>F(n,'t/b.d/')).concat([F('analysis.baf','t/c.d/')]))
      .runs.map(r=>[r.bruker,r.missing,a.BrukerD.taken(r),a.BrukerD.kind(r)]))()"""
    assert run(code) == [[True, [], ["baf", "idx", "ami"], "baf"], [True, [], ["baf"], "baf"]]


def test_a_signal_alone_goes_with_its_settings():
    code = """(()=>{const g=a.group([['ser','t/f.d/'],['scan.xml','t/f.d/'],['SampleInfo.xml','t/f.d/'],['apexAcquisition.method','t/f.d/Z.m/'],['apexAcquisition.method','t/f.d/A.m/'],['Storage.mcf_idx','t/f.d/'],
      ['fid','t/b.d/'],['analysis.baf','t/b.d/'],['apexAcquisition.method','t/b.d/A.m/'],['ser','t/n.d/']].map(([n,d])=>F(n,d)));
      return g.runs.map(r=>[a.BrukerD.kind(r),a.BrukerD.taken(r),r.apex||null])})()"""
    assert run(code) == [["ftms", ["ser", "scans", "sample", "apex"], "A.m/apexAcquisition.method"], ["baf", ["baf"], "A.m/apexAcquisition.method"], ["baf", [], None]]


def test_what_the_lc_measured_goes_with_the_run():
    code = """(()=>a.group([['analysis.baf','t/b.d/'],['chromatography-data.sqlite','t/b.d/'],['analysis.tdf','t/s.d/'],['analysis.tdf_bin','t/s.d/'],['chromatography-data.sqlite','t/s.d/'],
      ['analysis.yep','t/y.d/'],['chromatography-data.sqlite','t/y.d/']].map(([n,d])=>F(n,d))).runs.map(r=>[r.bruker,a.BrukerD.taken(r)]))()"""
    assert run(code) == [[True, ["baf", "lc"]], [True, ["tdf", "tdfbin", "lc"]], [True, ["yep", "lc"]]]


def test_the_files_of_hystar_go_with_the_run_or_are_the_run():
    code = """(()=>a.group([['analysis.baf','t/b.d/'],['b_1.unt','t/b.d/'],['b_1.u2','t/b.d/'],['c.unt','t/c.d/'],['c.unt','t/c.d/sub/'],['fid','t/f.d/'],['f.u2','t/f.d/'],['x.u2','t/']]
      .map(([n,d])=>F(n,d))).runs.map(r=>[r.bruker,a.BrukerD.taken(r),r.missing]))()"""
    # a run of the kinds that are not read stays refused
    assert run(code) == [[True, ["baf", "x:b_1.unt", "x:b_1.u2"], []], [True, ["x:c.unt"], []], [True, [], []]]


def test_a_recalibration_made_after_the_run_goes_with_the_folder():
    code = """(()=>a.group([['analysis.tdf','t/s.d/'],['analysis.tdf_bin','t/s.d/'],['calibration.sqlite','t/s.d/'],['analysis.baf','t/b.d/'],['calibration.sqlite','t/b.d/']]
      .map(([n,d])=>F(n,d))).runs.map(r=>a.BrukerD.taken(r)))()"""
    assert run(code) == [["tdf", "tdfbin", "cal"], ["baf", "cal"]]


def test_a_baf_beside_timstof_data_is_not_the_run():
    code = "(()=>a.group(['analysis.tdf','analysis.tdf_bin','analysis.baf','Calibrator.ami'].map(n=>F(n,'t/s.d/'))).runs.map(r=>a.BrukerD.taken(r)))()"
    assert run(code) == [["tdf", "tdfbin"]]


def test_the_lc_method_of_a_timstof_run_is_taken_from_its_method_folder():
    code = """(()=>a.group([F('analysis.tdf','t/s.d/'),F('analysis.tdf_bin','t/s.d/'),F('hystar.method','t/s.d/9.m/'),F('hystar.method','t/s.d/12.m/'),F('other.method','t/s.d/12.m/'),F('analysis.baf','t/b.d/'),F('hystar.method','t/b.d/3.m/')])
      .runs.map(r=>[a.BrukerD.taken(r),r.hystar]))()"""
    assert run(code) == [[["tdf", "tdfbin", "hystar"], "12.m/hystar.method"], [["baf"], "3.m/hystar.method"]]


def test_the_family_of_a_bruker_dataset_is_bruker_before_agilent():
    js = (WEB / "lettori-famiglie.js").read_text(encoding="utf-8").replace("export default LETTORI_FAM;", "").replace("window", "globalThis")
    names = ["x.d/analysis.tdf", "x.d/analysis.tdf_bin"]
    code = js + "const fam=(n)=>{const m=n.map(x=>x.toLowerCase());const first=is=>Object.keys(LETTORI_FAM).find(k=>m.some(x=>is(LETTORI_FAM[k],x)));return first((f,x)=>f.membri.some(p=>x.includes(p)))||first((f,x)=>f.ext.some(e=>x.endsWith(e)))||''};console.log(JSON.stringify([fam(%s),fam(['y.D/AcqData/MSScan.bin']),fam(['z.d/analysis.baf']),fam(['mix/0_B1/1/1SRef/fid','mix/0_B1/1/1SRef/acqus']),fam(['t.d/Analysis.yep']),fam(['i.d/ab_1.mcf','i.d/Storage.mcf_idx'])]))" % json.dumps(names)
    out = subprocess.run(["node", "-e", re.sub(r"^// @ts-check", "", code)], check=True, capture_output=True, encoding="utf-8").stdout
    assert json.loads(out) == ["bruker", "agilent", "bruker", "bruker", "bruker", "bruker"]


def test_a_member_keeps_the_capitals_it_has_on_the_disk():
    code = """(()=>a.group([F('Analysis.yep','t/y.d/'),F('analysis.baf','t/b.d/'),F('calibrator.ami','t/b.d/'),F('B_1.u2','t/b.d/')])
      .runs.map(r=>a.BrukerD.taken(r)
      .map(n=>a.BrukerD.member(r,n))).concat(a.BrukerD.member({files:{yep:{name:'S1.yep'}}},'yep')))()"""
    assert run(code) == [["Analysis.yep"], ["analysis.baf", "calibrator.ami", "B_1.u2"], "analysis.yep"]


def test_an_ion_trap_folder_is_a_run_of_its_kind():
    code = """(()=>a.group([F('Analysis.yep','t/y.d/'),F('desktop.ini','t/y.d/'),F('analysis.yep','t/z.d/'),F('analysis.baf','t/z.d/')])
      .runs.map(r=>[r.bruker,r.missing,a.BrukerD.taken(r),a.BrukerD.kind(r)]))()"""
    assert run(code) == [[True, [], ["yep"], "yep"], [True, [], ["baf"], "baf"]]


def test_an_ftms_folder_without_a_baf_has_nothing_to_read():
    """No module takes `ser` or `fid` of a `.d`: the page says it is an FT-ICR run (as `bruker::tdf_helpers::legacy_key`)."""
    code = """(()=>a.group([F('ser','t/f.d/'),F('fid','t/g.d/'),F('acqus','t/g.d/')]).runs.map(r=>[r.name,r.bruker,a.BrukerD.taken(r)]))()"""
    assert run(code) == [["f.d", True, []], ["g.d", True, []]]


def test_a_flex_sample_is_one_run_whatever_its_spots():
    """A folder with any name: the spectra of every spot are its members with their parameters, the maker's results are left, the other files go on."""
    code = """(()=>{const fs=[F('fid','plate/mix/0_B1/1/1SRef/'),F('acqus','plate/mix/0_B1/1/1SRef/'),F('procs','plate/mix/0_B1/1/1SRef/pdata/1/'),F('fid','plate/mix/0_B2/1/650.5.LIFT/1SRef/'),
        F('acqu','plate/mix/0_B2/1/650.5.LIFT/1SRef/'),F('fid','plate/other/0_A1/1/1SLin/'),F('acqus','plate/other/0_A1/1/1SLin/'),F('a.mzML','plate/')];
      const g=a.group(fs);return [g.runs.map(r=>[r.name,r.bruker,a.BrukerD.kind(r),r.flex.map(m=>m.name),a.mzmlName(r,[])]),g.rest.map(f=>f.name)]})()"""
    runs, rest = run(code)
    assert runs[0] == ["mix", True, "flex", ["mix/0_B1/1/1SRef/fid", "mix/0_B1/1/1SRef/acqus", "mix/0_B2/1/650.5.LIFT/1SRef/fid", "mix/0_B2/1/650.5.LIFT/1SRef/acqu"], "mix.mzML"]
    assert runs[1][0] == "other" and rest == ["a.mzML"]


def test_each_line_of_a_nu_image_is_a_run():
    """A folder with `integrated.index`, whatever its name: the raw samples beside it (`1.raw`) are not taken for a Thermo file."""
    code = """(()=>{const fs=['1.integ','1.raw','1.pulse','integrated.index','run.info'].flatMap(n=>[F(n,'t/img/00001/'),F(n,'t/img/00002/')]);
      const g=a.group([...fs,F('laser.info','t/img/')]);return [g.runs.map(r=>[r.name,r.missing,r.flex.map(m=>m.name),a.mzmlName(r,[])]),g.rest.map(f=>f.name)]})()"""
    runs, rest = run(code)
    assert runs[0] == ["00001.D", [], ["00001.D/1.integ", "00001.D/integrated.index", "00001.D/run.info"], "00001.mzML"]
    assert len(runs) == 2 and rest == ["laser.info"]


def test_a_flex_spot_or_spectrum_picked_alone():
    code = """(()=>[['0_B1/1/1SRef/'],['1SRef/'],['mix/0_B1/1/1SRef/']].map(([d])=>a.group([F('fid',d),F('acqus',d)]).runs.map(r=>[r.name,r.flex[0].name])))()"""
    assert run(code) == [[["0_B1", "0_B1/1/1SRef/fid"]], [["1SRef", "1SRef/fid"]], [["mix", "mix/0_B1/1/1SRef/fid"]]]


def test_a_fid_without_parameters_or_in_a_d_folder_is_not_a_flex_sample():
    code = """(()=>{const g=a.group([F('fid','x/0_B1/1/1SRef/'),F('fid','t/f.d/'),F('acqus','t/f.d/')]);return [g.runs.map(r=>[r.name,!!r.flex]),g.rest.length]})()"""
    assert run(code) == [[["f.d", False]], 1]


def test_an_image_in_containers_is_a_flex_run_and_beside_other_data_they_are_results():
    """`Storage.mcf_idx` with no `analysis.*`: every container goes to the module. A Q-TOF run has the same files for its results: they are left."""
    code = """(()=>{const c=['Storage.mcf_idx','ab_1.mcf','ab_1.mcf_idx','Measure.FAMSMethod'];
      const g=a.group([...c.map(n=>F(n,'t/img.d/')),...c.map(n=>F(n,'t/lost/')),...c.map(n=>F(n,'t/q.d/')),F('analysis.baf','t/q.d/')]);
      return [g.rest.map(f=>f.name),g.runs.map(r=>[r.name,r.bruker,r.missing,a.BrukerD.kind(r),(r.flex||[]).map(m=>m.name),a.mzmlName(r,[])])]})()"""
    rest, runs = run(code)
    names = ["Storage.mcf_idx", "ab_1.mcf", "ab_1.mcf_idx"]
    assert rest == []
    assert runs[0] == ["img.d", True, [], "flex", ["img.d/" + n for n in names], "img.mzML"]
    assert runs[1][:5] == ["lost.D", True, [], "flex", ["lost.D/" + n for n in names]]
    assert runs[2][:5] == ["q.d", True, [], "baf", []]


def test_an_empty_signal_does_not_hide_the_containers_of_an_ft_icr():
    """An imaging run of a solariX keeps its spectra in the containers and leaves a `ser` of no bytes; with a signal inside, the run is computed from it."""
    code = """(()=>{const sized=(n,d,s)=>{const f=F(n,d);Object.defineProperty(f,'size',{value:s});return f};
      const all=(d,s)=>[F('Storage.mcf_idx',d),F('ab_1.mcf',d),F('ab_1.mcf_idx',d),sized('ser',d,s),F('apexAcquisition.method',d+'A.m/')];
      return a.group([...all('t/e.d/',0),...all('t/s.d/',8)]).runs.map(r=>[r.name,a.BrukerD.kind(r),(r.flex||[]).map(m=>m.name)])})()"""
    names = ["e.d/" + n for n in ("Storage.mcf_idx", "ab_1.mcf", "ab_1.mcf_idx")]
    assert run(code) == [["e.d", "flex", names], ["s.d", "ftms", []]]


def test_a_baf_with_another_name_is_taken_beside_its_index():
    code = """(()=>a.group(['S_1.baf','analysis.baf_idx','extension.baf'].map(n=>F(n,'t/r.d/')).concat(['S_1.baf','S_2.baf','analysis.baf_idx'].map(n=>F(n,'t/two.d/')))).runs
      .map(r=>[r.bruker,a.BrukerD.taken(r),a.BrukerD.taken(r).map(n=>a.BrukerD.member(r,n))]))()"""
    assert run(code) == [[True, ["baf", "idx"], ["S_1.baf", "analysis.baf_idx"]], [False, [], []]]


def test_a_minitdf_export_is_one_bruker_run_and_names_a_missing_bin():
    code = """(()=>{const g=a.group([['a.ms2spectrum.parquet','t/x/'],['a.ms2spectrum.bin','t/x/'],['b.mzcalib.parquet','t/x/'],['a.ms2spectrum.parquet','t/y.d/']].map(([n,d])=>F(n,d)));
      return g.runs.map(r=>[r.name,a.BrukerD.kind(r),a.BrukerD.taken(r).length,r.missing])})()"""
    assert run(code) == [["x.D", "mini", 3, []], ["y.d", "mini", 1, ["a.ms2spectrum.bin"]]]
