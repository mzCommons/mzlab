"""The page pairs an `.imzML` with its `.ibd` (mzlab/web/imzml-pair.js, run by node) by the rule of crates/mzlab-lettori/src/pair.rs: same folder, same name, any case; a half alone is told."""
import json
import subprocess
from pathlib import Path

JS = Path(__file__).resolve().parents[1] / "mzlab/web/imzml-pair.js"


def pair(*paths):
    code = f"""const {{ pairImzml }} = await import({json.dumps(JS.as_uri())});
const files = {json.dumps(paths)}.map(p => ({{ name: p.split("/").pop(), dir: p.slice(0, p.lastIndexOf("/") + 1) }}));
const r = pairImzml(files, (f, stem) => f.dir + "\\0" + stem.toLowerCase());
console.log(JSON.stringify([r.files.map(f => [f.dir + f.name, f.mzlabParts ? f.mzlabParts.map(b => b.dir + b.name).join() : null]), r.alone]));"""
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout)


def test_the_two_files_are_one_in_any_order_and_case():
    assert pair("a.ibd", "x.mzML", "A.imzML") == [[["x.mzML", None], ["A.imzML", "a.ibd"]], []]


def test_only_inside_the_same_folder():
    assert pair("p/s.imzML", "q/s.imzML", "q/s.ibd", "p/s.ibd") == [[["p/s.imzML", "p/s.ibd"], ["q/s.imzML", "q/s.ibd"]], []]
    assert pair("p/s.imzML", "q/s.ibd") == [[], ["s.imzML", "s.ibd"]]


def test_a_half_alone_is_told_and_the_others_go_on():
    assert pair("b.imzML", "c.raw", "d.ibd") == [[["c.raw", None]], ["b.imzML", "d.ibd"]]


def test_an_openlab_injection_takes_the_files_of_its_spectra():
    assert pair("p/R.MSPeak.bin", "p/r.dx", "p/R.msscan.bin", "q/r.MSScan.bin") == [[["p/r.dx", "p/R.msscan.bin,p/R.MSPeak.bin"], ["q/r.MSScan.bin", None]], []]
    assert pair("a.dx", "b.imzML") == [[["a.dx", None]], ["b.imzML"]]
