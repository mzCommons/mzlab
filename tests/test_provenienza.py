"""Provenance of the exported tables (provenance/1): every export of the program that leaves a table passes its provenance
(`table:` in the options of dlx()/dl()/PROV.tsv()), and the Rust engine is the only place that writes the line (mzlab-core::provenance,
unit tests there; the files really downloaded are proved by tests_e2e/e2e_provenienza.py)."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
# the tabular exports of the program: file -> number of calls that must carry the provenance
DLX = {"pannelli.js": 1, "bianco.js": 1, "pca.js": 1, "kmd.js": 1, "pfas.js": 1, "profilo-corpo.js": 1, "origine.js": 1,
       "composizione.js": 2, "libreria-corpo.js": 1, "libreria-finestra.js": 1, "libreria-tutti.js": 1, "riferimento-corpo.js": 1, "mappa-tabella.js": 1, "integrazioni-manuali.js": 1,
       "quancurve.js": 1}
DL = {"riferimento-corpo.js": 1, "liste-panel.js": 1, "liste-lab.js": 1, "samples-panel.js": 1}                       # CSV / TSV files
CLIP = {"banco.js": 1, "mappa-tabella.js": 1, "tdati.js": 1, "libreria-corpo.js": 1, "libreria-finestra.js": 1, "samples-panel.js": 1, "profilo-corpo.js": 1}      # tables copied to the clipboard


def call(src, i):
    """text of the call whose '(' is at src[i] (strings and regexes of these call sites do not unbalance the parentheses)"""
    d = 0
    for j in range(i, len(src)):
        d += (src[j] == "(") - (src[j] == ")")
        if d == 0:
            return src[i:j + 1]
    raise AssertionError("unbalanced")


def calls(name, head):
    src = (WEB / name).read_text(encoding="utf-8")
    return [call(src, m.end() - 1) for m in re.finditer(head + r"\(", src) if not src[:m.start()].endswith("function ")]


def test_every_dlx_carries_the_provenance():
    for name, n in DLX.items():
        c = calls(name, r"\bdlx")
        assert len(c) == n and all(re.search(r"\{ (p(: \w+)?, )?table: \"[\w-]+\"", x) for x in c), (name, [x[-80:] for x in c])
    # no export outside the list
    for f in WEB.glob("*.js"):
        if f.name not in DLX and f.name not in ("xlsx.js", "provenienza.js"):
            assert not re.search(r"\bdlx\(", f.read_text(encoding="utf-8")), f.name


def test_every_tabular_dl_carries_the_provenance():
    for name, n in DL.items():
        c = [x for x in calls(name, r"\bdl") if "tab-separated" in x or "text/csv" in x]
        assert len(c) == n and all("table:" in x for x in c), (name, c)


def test_clipboard_copies_use_the_same_helper():
    for name, n in CLIP.items():
        assert (WEB / name).read_text(encoding="utf-8").count("PROV.tsv(") >= n, name


def test_one_helper_and_the_engine_writes_the_line():
    assert "api/provenance" in (WEB / "provenienza.js").read_text(encoding="utf-8")
    rust = (WEB.parent.parent / "crates" / "mzlab-core" / "src" / "provenance.rs").read_text(encoding="utf-8")
    assert '"provenance/1"' in rust and '# mzLab ' in rust
    # the schema name lives in the engine and in the helper only: a second copy would be a second schema
    for f in WEB.glob("*.js"):
        if f.name not in ("provenienza.js", "xlsx.js", "explore.js", "lr-map.js"):
            assert "provenance/1" not in f.read_text(encoding="utf-8"), f.name


def test_own_imports_skip_the_provenance_line():
    # the sample table is read in Rust, which drops the `#` lines: tested by `a_provenance_line_of_an_export_is_skipped` (samples/table_tests.rs)
    rust = WEB.parent.parent / "crates" / "mzlab-core" / "src" / "samples" / "import_text.rs"
    assert "starts_with('#')" in rust.read_text(encoding="utf-8")
    # the CSV of a list is read in Rust, where the `#` provenance line is skipped: tested by `wrong_rows_carry_their_file_line` (crates/mzlab-core/src/reflist/tests.rs)


def test_default_on_and_mzfinder_opts_out():
    """the helpers add the provenance unless told `false`; every CSV/xlsx of mzFinder (files for mzmine, GNPS, ...) says false"""
    assert "prov !== false" in (WEB / "explore.js").read_text(encoding="utf-8") and "prov !== false" in (WEB / "xlsx.js").read_text(encoding="utf-8")
    tp = WEB.parent.parent / "TP_Mine" / "js"
    for name in ("28_untarget_export.js", "38_feature_export.js"):
        src = (tp / name).read_text(encoding="utf-8")
        for m in re.finditer(r"G\.dlx?\(", src):
            c = call(src, m.end() - 1)
            if "text/csv" in c or m.group().startswith("G.dlx"):
                assert c.rstrip(")").rstrip().endswith("false"), (name, c[-90:])


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_a_copied_table_has_no_formulas():
    """The clipboard and the .tsv files go through PROV.tsv: a name is never run by the spreadsheet, a number stays a number."""
    code = "const vm=require('vm'),fs=require('fs');const c={window:{},I18N:{t:k=>k},E:{files:[],panels:[]},URLSearchParams,fetch:async()=>({ok:true,text:async()=>'provenance/1\\n# mzLab 1.0.0 · table=x'})};vm.createContext(c);" \
        "vm.runInContext(fs.readFileSync(%s,'utf8')+';this.P=PROV',c);c.P.tsv(%s).then(async t=>console.log(JSON.stringify([t, await c.P.tsv(t), await c.P.tsv(%s)])))"
    text = "file\tshift\n=SUM(A1)\t-0.5\n-20C\t+1.2e-3\n@x\t-\n'q\t-5%\n"
    out, again, csv = json.loads(subprocess.run(["node", "-e", code % (json.dumps(str(WEB / "provenienza.js")), json.dumps(text), json.dumps("a,b\n-x,1\n"))],
                                           check=True, capture_output=True, encoding="utf-8").stdout)
    assert out.split("\n")[1:] == ["file\tshift", "'=SUM(A1)\t-0.5", "'-20C\t+1.2e-3", "'@x\t-", "'q\t-5%", ""]
    assert again == out and csv.endswith("\na,b\n-x,1\n")          # once only; the engine guards its own CSV


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_a_build_that_is_not_a_release_names_itself():
    """The site is published many times under one version: its tables name the build. A release has the plain version only."""
    code = "const vm=require('vm'),fs=require('fs');const c={window:{MZLAB_VERSION:'9.9.9',MZLAB_BUILD:%s},E:{files:[],panels:[]}};vm.createContext(c);" \
        "vm.runInContext(fs.readFileSync(%s,'utf8')+';this.P=PROV',c);console.log(JSON.stringify(Object.entries(c.P.ctx({table:'x'}))))"
    got = {b: json.loads(subprocess.run(["node", "-e", code % (json.dumps(b), json.dumps(str(WEB / "provenienza.js")))],
                                        check=True, capture_output=True, encoding="utf-8").stdout) for b in ("9.9.9+abc1234", "9.9.9")}
    assert got["9.9.9+abc1234"][0] == ["build", "9.9.9+abc1234"]
    assert "build" not in dict(got["9.9.9"])
