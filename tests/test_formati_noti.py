"""The one table of recognised instrument formats (mzlab/web/formati-noti.js, run by node): vendor and format of each, readable or not, and its agreement with
order.rs (EXT), tools/converti.py and the file-like words of the bug report."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
pytestmark = pytest.mark.skipif(not shutil.which("node"), reason="node missing")


def node(js: str):
    uri = (ROOT / "mzlab/web/formati-noti.js").as_uri()
    src = f"globalThis.window={{}};const F=await import({uri!r});process.stdout.write(JSON.stringify({js}))"
    r = subprocess.run(["node", "--input-type=module", "-e", src], capture_output=True, text=True, encoding="utf-8", check=True)
    return json.loads(r.stdout)


@pytest.mark.parametrize("name,label,st", [
    ("a.raw", "Thermo / Waters .raw", "read"),
    ("a.WIFF", "SCIEX .wiff", "read"),
    ("a.wiff.scan", "SCIEX .wiff.scan", "read"),
    ("a.wiff2", "SCIEX .wiff2", "unsupported"),
    ("a.d", "Agilent / Bruker .d", "read"),
    ("analysis.baf", "Bruker .baf", "read"),
    ("analysis.tdf", "Bruker .tdf / .tsf", "read"),
    ("x.lcd", "Shimadzu .lcd / .qgd / .gcd", "read"),
    ("x.lcdx", "Shimadzu .lcdx", "unsupported"),
    ("run.mzPeak", "PSI mzPeak", "read"),
    ("tissue.imzML", "Imaging imzML", "read"),
    ("run.UIMF", "PNNL UIMF", "read"),
    ("run.mbi", "MOBILion MBI", "read"),
    ("acid.jpf", "JEOL .jpf", "read"),
    ("acid.jsp", "JEOL .jsp", "read"),
    ("acid.JDX", "IUPAC JCAMP-DX", "read"),
    ("run.h5", "TOFWERK TofDaq", "read"),
    ("run.iarc", "Elementar / Isoprime .iarc", "read"),
    ("run.itm", "IONTOF .itm", "read"),
    ("run.itax", "IONTOF .itax", "read"),
    ("run.mcd", "Standard BioTools .mcd", "read"),
    ("run.sac", "Pfeiffer Vacuum .sac", "read"),
    ("run.datx", "Advion .datx", "read"),
    ("DATA01.ICP", "Agilent ICP-MS ChemStation", "read"),
    ("run.imexp", "Thermo Qtegra", "unsupported"),
    ("run.spc", "GRAMS .spc", "read"),
    ("run.gaml", "Thermo GAML", "read"),
    ("run.AnIML", "ASTM AnIML", "read"),
    ("run.mea", "G.A.S. .mea", "read"),
    ("run.mea.gz", "G.A.S. .mea", "read"),
    ("R1.HITS", "CAMECA .HITS", "unsupported"),
    ("a.run", "Shimadzu Axima .run", "read"),
    ("list.MGF", "Text MGF, MS2, DTA, PKL, XY", "read"),
    ("MsData.FFC", "JEOL AccuTOF FastFlight", "read"),
    ("run.QMP", "Pfeiffer Vacuum Quadera", "read"),
    ("run.mzDB", "ProFI mzDB", "read"),
    ("A1_MS_1.T2D", "SCIEX .t2d", "read"),
    ("run.xms", "Bruker / Varian .xms", "read"),
    ("run.PEG", "LECO .peg / .smp", "read"),
    ("run.smp", "LECO .peg / .smp", "read"),
    ("run.UEP", "Waters .uep", "read"),
    ("run.sms", "Varian .sms", "read"),
    ("gas.dat", "Agilent / Thermo / Hiden Analytical EZChrom / ELEMENT / MASsoft", "read"),
    ("run.dxf", "Thermo Isodat", "read"),
    ("run.CAF", "Thermo Isodat", "read"),
    ("run.cmbx", "Thermo .cmbx", "read"),
    ("run.dx", "Agilent / IUPAC .dx", "read"),
    ("run.prm", "DataApex Clarity .prm", "read"),
    ("run.dat.asc", "Agilent / Thermo EZChrom / ELEMENT", "read"),
    ("run.Result", "Cytiva UNICORN", "read"),
    ("FID1A.CH", "Agilent .ch / .uv", "read"),
])
def test_classify_known(name, label, st):
    got = node(f"F.classify({name!r})")
    assert got["label"] == label and got["st"] == st


@pytest.mark.parametrize("name", ["x.xyz", "notes.txt", "wiff2", "a.wiff3", "photo.png"])
def test_classify_unknown(name):
    assert node(f"F.classify({name!r})") is None


def test_table_agrees_with_other_lists():
    exts = node("F.FORMATI.map(f=>f.ext)")
    names = (ROOT / "crates/mzlab-core/src/runname.rs").read_text(encoding="utf-8")
    rust = set(re.findall(r'"(\w+)"', re.search(r"const EXT: \[&str; \d+\] = \[(.*?)\];", names, re.S).group(1)))
    assert {"raw", "wiff", "wiff2", "d", "cdf", "mzpeak"} <= rust and {"raw", "wiff", "wiff2", "d", "cdf", "mzpeak"} <= {e.lstrip(".") for e in exts}
    conv = (ROOT / "tools/converti.py").read_text(encoding="utf-8")
    assert all(e in exts for e in re.findall(r'"(\.wiff2?)"', conv))
    # every extension of the table is a file-like word of the bug report (no file name in a report)
    out = node("[" + ",".join(f"{('x' + e)!r}" for e in exts) + "].map(n=>F.classify(n)&&n)")
    assert all(out)
    br = subprocess.run(["node", "--input-type=module", "-e", f"import * as B from {(ROOT / 'mzlab/web/bug-report-testo.js').as_uri()!r};process.stdout.write(JSON.stringify(" + "[" + ",".join(f"{('failed s' + e)!r}" for e in exts) + "].map(n=>B.anonimizza(n))))"], capture_output=True, text=True, check=True)
    assert all("<file>" in x for x in json.loads(br.stdout)), br.stdout


def test_a_format_with_its_own_reason_names_a_text_of_the_catalog():
    why = node("F.FORMATI.filter(f=>f.why).map(f=>[f.ext,f.st,f.why])")
    assert why == [[".hits", "unsupported", "err.file.atomHits"], [".imexp", "unsupported", "err.file.qtegra"]]
    en = (ROOT / "mzlab/web/lang/en/errors-file.js").read_text(encoding="utf-8")
    assert all(f'"{w[2]}"' in en for w in why)


def test_wiff2_is_never_a_reader():
    assert node("F.FORMATI.filter(f=>f.ext==='.wiff2').map(f=>f.st)") == ["unsupported"]


@pytest.mark.parametrize("platform,must,must_not", [
    ("Win32", ["wiff2.how.win.1"], ["docker run"]),
    ("MacIntel", ["wiff2.how.mac.2", "--platform linux/amd64", "/data/FILE.wiff2"], ["wiff2.how.win.1"]),
    ("Linux x86_64", ["wiff2.how.linux.1", "docker run"], ["--platform"]),
    ("Linux armv8l", ["wiff2.how.other"], ["docker run"]),
    ("iPad", ["wiff2.how.other"], ["docker run"]),
])
def test_wiff2_conversion_steps_follow_the_computer(platform, must, must_not):
    html = node(f"F.wiff2How(k => k, {json.dumps(platform)})")
    assert "wiff2.how.pair" in html
    assert all(x in html for x in must), html
    assert not any(x in html for x in must_not), html
