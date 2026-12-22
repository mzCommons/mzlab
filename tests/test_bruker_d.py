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
    prelude = "const a=require(%r);const F=(n,p)=>{const f=new File(['x'],n);Object.defineProperty(f,'webkitRelativePath',{value:p+n});return f};" % str(WEB / "agilent-d.js")
    out = subprocess.run(["node", "-e", prelude + "(async()=>{const r=await(" + code + ");console.log(JSON.stringify(r))})()"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_a_bruker_folder_is_a_bruker_run_not_a_broken_agilent_one():
    code = """(()=>{const fs=['analysis.tdf','analysis.tdf_bin','analysis.tdf-wal','chromatography-data.sqlite'].map(n=>F(n,'t/s1.d/')).concat([F('analysis.tsf','t/m.d/')]);
      const g=a.group(fs);return g.runs.map(r=>[r.name,r.bruker,Object.keys(r.files).sort(),r.missing])})()"""
    runs = run(code)
    assert runs[0] == ["s1.d", True, ["tdf", "tdfbin", "tdfwal"], []]
    assert runs[1] == ["m.d", True, ["tsf"], ["analysis.tsf_bin"]]


def test_a_bin_without_its_database_is_a_bruker_run_that_names_it():
    code = """(()=>a.group([F('analysis.tsf_bin','t/t.d/'),F('analysis.tdf_bin','t/u.d/')]).runs.map(r=>[r.name,r.bruker,r.missing]))()"""
    assert run(code) == [["t.d", True, ["analysis.tsf"]], ["u.d", True, ["analysis.tdf"]]]


def test_an_agilent_folder_is_not_bruker():
    code = """(()=>{const fs=[F('MSScan.bin','t/a.D/AcqData/'),F('MSPeak.bin','t/a.D/AcqData/')];return a.group(fs).runs.map(r=>[r.bruker,r.missing])})()"""
    assert run(code) == [[False, []]]


def test_a_baf_folder_is_a_bruker_run_with_its_recalibration():
    code = """(()=>a.group(['analysis.baf','analysis.baf_idx','Calibrator.ami','fid'].map(n=>F(n,'t/b.d/')).concat([F('analysis.baf','t/c.d/')]))
      .runs.map(r=>[r.bruker,r.missing,a.BrukerD.taken(r),a.BrukerD.family(r)]))()"""
    assert run(code) == [[True, [], ["baf", "ami"], "brukerbaf"], [True, [], ["baf"], "brukerbaf"]]


def test_a_baf_beside_timstof_data_is_not_the_run():
    code = "(()=>a.group(['analysis.tdf','analysis.tdf_bin','analysis.baf','Calibrator.ami'].map(n=>F(n,'t/s.d/'))).runs.map(r=>a.BrukerD.taken(r)))()"
    assert run(code) == [["tdf", "tdfbin"]]


def test_the_family_of_a_bruker_dataset_is_bruker_before_agilent():
    js = (WEB / "lettori-famiglie.js").read_text(encoding="utf-8").replace("export default LETTORI_FAM;", "").replace("window", "globalThis")
    names = ["x.d/analysis.tdf", "x.d/analysis.tdf_bin"]
    code = js + "const fam=(n)=>{const m=n.map(x=>x.toLowerCase());return Object.keys(LETTORI_FAM).find(k=>m.some(x=>LETTORI_FAM[k].ext.some(e=>x.endsWith(e))||LETTORI_FAM[k].membri.some(p=>x.includes(p))))||''};console.log(JSON.stringify([fam(%s),fam(['y.D/AcqData/MSScan.bin']),fam(['z.d/analysis.baf'])]))" % json.dumps(names)
    out = subprocess.run(["node", "-e", re.sub(r"^// @ts-check", "", code)], check=True, capture_output=True, encoding="utf-8").stdout
    assert json.loads(out) == ["bruker", "agilent", "brukerbaf"]


def test_legacy_bruker_folders_name_their_kind():
    """YEP, FT-ICR and FLEX MALDI get the same keys as `bruker::tdf_helpers::legacy_key` (crates/mzlab-lettori/tests/robustness_bruker.rs)."""
    code = """(()=>{const g=a.group([F('analysis.yep','t/y.d/'),F('ser','t/f.d/'),F('fid','t/g.d/'),F('acqus','t/g.d/')]);
      return g.runs.map(r=>[r.name,r.bruker,a.BrukerD.legacyKey(r)])})()"""
    assert run(code) == [["y.d", True, "err.file.brukerYep"], ["f.d", True, "err.file.brukerFtms"], ["g.d", True, "err.file.brukerFtms"]]


def test_a_flex_maldi_run_is_named_among_the_ignored_files():
    prelude = "const C=require(%r);" % str(WEB / "cartella-carica.js")
    code = prelude + "const f=n=>new File(['x'],n);console.log(JSON.stringify([C.flexMaldi([f('fid'),f('acqu')]),C.flexMaldi([f('fid'),f('acqus')]),C.flexMaldi([f('fid')])]))"
    out = subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8").stdout
    assert json.loads(out) == [True, True, False]
