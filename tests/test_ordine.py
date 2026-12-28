"""Order of the files and unit of the times (mzlab/web/ordine.js, run by node) and the time read from a name (mzlab/project.py)."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from mzlab.project import guess_sample

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "ordine.js"
needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def run(code):
    out = subprocess.run(["node", "-e", f"const o=require({str(JS)!r});{code}"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def order(files):
    return run(f"console.log(JSON.stringify(o.orderFiles({json.dumps(files)}).map(f=>f.name)))")


def f(name, **kw):
    return {"name": name, "time": None, "conc": None, "cunit": None, **kw}


@needs_node
def test_time_order_mixed_units():
    # times arrive already in minutes (2 h = 120, 1 d = 1440): growing time whatever the input order
    names = [("c_1d", 1440), ("a_2h", 120), ("d_t0", 0), ("b_30min", 30), ("e_none", None)]
    assert order([f(n, time=t) for n, t in names]) == ["d_t0", "b_30min", "a_2h", "c_1d", "e_none"]


@needs_node
def test_time_wins_over_concentration_and_ties_by_name():
    fs = [f("z", time=5, conc=1), f("a", time=5, conc=9), f("m", time=1)]
    assert order(fs) == ["m", "a", "z"]


@needs_node
def test_standards_by_concentration_units_converted():
    fs = [f("s_a", conc=1, cunit="mg/L"), f("s_b", conc=500, cunit="µg/L"), f("s_c", conc=2, cunit="mg/L"), f("s_d", conc=0.4, cunit="g/L")]
    assert order(fs) == ["s_b", "s_a", "s_c", "s_d"]
    assert order([f("p", conc=1, cunit="ppb"), f("q", conc=1, cunit="ppm")]) == ["p", "q"]
    assert order([f("a", conc=9, cunit="pg/mL"), f("b", conc=1, cunit="ng/mL"), f("c", conc=1, cunit="nM")]) == ["a", "b", "c"], "an amount has no place on the scale of the masses"
    assert order([f("a", conc=1, cunit="µM"), f("b", conc=50, cunit="nM"), f("c", conc=2, cunit="nmol/L"), f("d", conc=3, cunit="xyz")]) == ["c", "b", "a", "d"]


@needs_node
def test_mass_and_molar_units_never_mix():
    """The rule of `molar_factor` and `conc_in` of the engine (samples/variable_classes.rs): amounts convert among themselves, never to a mass."""
    units = ["M", "mM", "µM", "\u03bcM", "uM", "nM", " pM ", "fM", "mol/L", "µmol/L", "nmol mL-1", "NMOL/L", "pmol/µL"]
    assert run(f"console.log(JSON.stringify({json.dumps(units)}.map(o.molarFactor)))") == [1, 1e-3, 1e-6, 1e-6, 1e-6, 1e-9, 1e-12, 1e-15, 1, 1e-6, 1e-6, 1e-9, 1e-6]
    other = ["nm", "mm", "nmol", "nmol/g", "nM-1", "ppb", "mg/L", "GM", "", None]
    assert run(f"console.log(JSON.stringify({json.dumps(other)}.map(o.molarFactor)))") == [None] * len(other)
    pairs = [(0.7, "µM", "nM"), (1500, "nmol/L", "µM"), (500, "ppb", "mg/L"), (3, "xyz", "xyz"), (1, "nM", "µg/L"), (1, "mg/L", "mM"), (1, "nM", "xyz")]
    assert run(f"console.log(JSON.stringify({json.dumps(pairs)}.map(p=>o.concIn(...p))))") == [700, 1.5, 0.5, 3, None, None, None]
    read = [(5, "nmol/L"), (20, "pM"), (2, "M"), (0.3, "umol/L"), (7, "mmol L-1")]
    got = run(f"console.log(JSON.stringify({json.dumps(read)}.map(p=>Object.values(o.concRead(...p)))))")
    assert got == [[5, "nM"], [0.02, "nM"], [2000, "mM"], [0.3, "µM"], [7, "mM"]]


@needs_node
def test_natural_alphabetical_and_stable():
    assert order([f("file10"), f("file2"), f("File1"), f("file02")]) == ["File1", "file2", "file02", "file10"]
    assert order([f("b"), f("a"), f("B")]) == ["a", "b", "B"]
    twin = [{**f("same"), "id": 1}, {**f("same"), "id": 2}]
    assert run(f"console.log(JSON.stringify(o.orderFiles({json.dumps(twin)}).map(f=>f.id)))") == [1, 2]
    assert order(list(reversed([f(f"x{i}") for i in range(12)]))) == [f"x{i}" for i in range(12)]


@needs_node
def test_deterministic_whatever_the_input_order():
    fs = [f("t_a", time=10), f("t_b", time=5), f("t_c", time=5), f("t_d")]
    assert order(fs) == order(list(reversed(fs))) == ["t_b", "t_c", "t_a", "t_d"]


@needs_node
def test_time_units_conversion_and_parsing():
    assert run("console.log(JSON.stringify([o.timeShown(90,'h'),o.timeShown(2880,'d'),o.timeShown(30,'min'),o.timeShown(null,'h'),o.timeStored(1.5,'h'),o.timeStored(2,'d')]))") == [1.5, 2, 30, None, 90, 2880]
    assert run("console.log(JSON.stringify(['','12','0,5','1.25',' 3 ','-1','1e3','abc','1,2,3','.5','5.'].map(o.parseDecimal)))") == [None, 12, 0.5, 1.25, 3, None, None, None, None, 0.5, 5]


@needs_node
def test_list_time_whole_hours_in_hours():
    # side-list rows: exact multiples of 60 min read in hours, anything else stays in minutes (0 is not an hour count)
    assert run("console.log(JSON.stringify([180,480,60,90,45,0,null].map(o.fmtTimeList)))") == ["3 h", "8 h", "1 h", "90 min", "45 min", "0 min", ""]


def test_time_read_from_the_name_with_units_and_raw():
    assert guess_sample("irr_t30.mzML")[1] == 30
    assert guess_sample("irr_2h.mzML")[1] == 120
    assert guess_sample("irr_1d.mzML")[1] == 1440
    assert guess_sample("irr_2giorni.mzML")[1] == 2880
    assert guess_sample("file10.mzML")[1] is None
    # a .raw gets the same reading as the mzML it is converted to
    for stem in ("irr_t30", "campione_2h", "plain"):
        assert guess_sample(stem + ".raw") == guess_sample(stem + ".mzML")


@needs_node
def test_hr_group_table():
    cases = [({"kind": "full"}, "full"), ({"kind": "ms2"}, "ms2"), ({"kind": "full", "dda": True}, "dda"), ({"kind": "ms2", "dda": True}, "dda"), ({"kind": "ms2", "ugrp": "A"}, "u:A"),
             ({"kind": "full", "infusion": True}, "infusion"), ({"kind": "ms2", "dda": True, "infusion": True}, "infusion"), ({"kind": "full", "dda": False}, "full"),
             # the engine's word wins, the kind set by hand wins over it, an old session falls back to its kind
             ({"kind": "full", "mode": "dia"}, "dia"), ({"kind": "ms2", "mode": "prm"}, "prm"), ({"kind": "full", "mode": "dda", "manual": True}, "full"),
             ({"kind": "pda"}, "uv"), ({"kind": "mrm", "mode": "mrm"}, "mrm"), ({"kind": "full", "mode": "sim"}, "sim")]
    assert run(f"console.log(JSON.stringify({json.dumps([c for c, _ in cases])}.map(o.hrGroup)))") == [g for _, g in cases]
    assert run("console.log(JSON.stringify(['a.mzML','a.mzML#MS2','b#MS1'].map(o.fileBase)))") == ["a.mzML", "a.mzML", "b"]


def test_infusion_like():
    from types import SimpleNamespace as S

    from mzlab.explore import infusion_like
    assert not infusion_like([])
    assert infusion_like([S(rt=0.5)])
    assert infusion_like([S(rt=1.0), S(rt=1.0), S(rt=1.0)])
    assert not infusion_like([S(rt=1.0), S(rt=1.5)])


@needs_node
def test_a_file_whose_parts_open_together_is_one_row():
    fs = [{"file": "a.mzML#Full", "kind": "full", "dda": 1}, {"file": "a.mzML#MS2", "kind": "ms2", "dda": 1},
          {"file": "b.mzML#Full", "kind": "full", "acq": ["DIA"]}, {"file": "b.mzML#MS2", "kind": "ms2", "acq": ["DIA"]},
          {"file": "c.mzML#Full", "kind": "full", "acq": ["PRM"]}, {"file": "c.mzML#MS2", "kind": "ms2", "acq": ["PRM"]}, {"file": "d.mzML", "kind": "full"}]
    # the MS2 panel of a PRM does not follow its Full Scan: two rows
    assert run(f"globalThis.ESP={{voce:k=>({{spettri:k!=='mrm'}})}};console.log(JSON.stringify(o.rowsOf({json.dumps(fs)}).map(f=>f.file)))") == ["a.mzML#Full", "b.mzML#Full", "c.mzML#Full", "c.mzML#MS2", "d.mzML"]


@needs_node
def test_the_folders_of_the_open_files_are_saved_and_read_back():
    out = run("""globalThis.window={};globalThis.CartCarica={dir:f=>f.d||""};globalThis.E={files:[{file:"a.mzML#MS2"},{file:"b.mzML"}]};const F=o.FOLDERS;
const none=F.saved()??null;F.note({name:"a.mzML",d:"lab/day 1"});F.note({name:"gone.mzML",d:"x"});F.note({name:"b.mzML",mzlabNat:{members:[{blob:{d:"lab/day 2"}}]}});
const s=F.saved();F.note({name:"a.mzML"});const again=F.saved();F.load(s);F.load(undefined);globalThis.CartPP={S:{name:"lab",items:[{name:"a.mzML",dir:""},{name:"b.mzML",dir:"sub/"}]}};console.log(JSON.stringify([none,s,again,F.saved(),[F.of({name:"a.mzML"}),F.of({name:"b.mzML"}),F.of({name:"a.mzML",d:"x"})]]))""")
    both = {"a.mzML": "lab/day 1", "b.mzML": "lab/day 2"}
    assert out == [None, both, {"b.mzML": "lab/day 2"}, both, ["lab", "", "x"]]       # the same name loaded again without a folder has none; a file no longer in the list is not saved


@needs_node
def test_a_run_has_one_name_whatever_its_format():
    engine = (JS.parents[2] / "crates/mzlab-core/src/runname.rs").read_text(encoding="utf-8").split("pub const EXT")[1].split("];")[0]
    ext = re.findall(r'"([\w.]+)"', engine)
    assert run("console.log(JSON.stringify(o.RUN_EXT.split('|')))") == [re.escape(e) for e in ext]
    names = [f"lab/S1.5.{e}" for e in ext if e != "gz"] + ["S1.5.mzML.gz", "S1.5.LCD#MS2", "S1.5", "std_0.5ppm", "T5.wiff.mzML", ".raw"]
    assert run(f"console.log(JSON.stringify({json.dumps(names)}.map(o.runLabel)))") == ["s1.5"] * (len(ext) + 2) + ["std_0.5ppm", "t5.wiff", ".raw"]
    # a sample table without extensions finds the runs of every maker, and `S1` never takes the place of `S1.5`
    files = ["S1.lcd", "S1.5.qgd", "blank.mzML.gz", "std.cdf"]
    got = run(f"console.log(JSON.stringify(o.matchTableFiles({json.dumps(files)},['S1.5','std','blank','S1'])))")
    assert got == {"matches": [1, 3, 2, 0], "ambiguous": []}
