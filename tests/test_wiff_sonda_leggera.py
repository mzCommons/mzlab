"""The `probe` of the `sciex` module (shell.js asks it for every .wiff pair before the engine opens it) reads the blocks of sample 0 only: the bytes it reads of the
.wiff.scan are the same for a pair of one Full Scan sample and for a pair of six, where it read the heads of every sample (2.2x slower loading of Full Scan
pairs). A variant in another sample is still said by its method (`mistopi`: sample 2 code 6). Synthetic pairs (Writer of tools/wiff_riferimento.py) only.
Skipped without cargo, wasm-bindgen or node."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
sys.path.insert(0, str(ROOT / "tools"))
from wiff_riferimento import Writer, header, ion_spray

# probe(names, sizes, read) with a read that counts the bytes asked of each member; prints {"info": ..., "reads": [bytes per member]}
PROBE = ("const fs=require('fs'),path=require('path'),w=require(process.argv[1]+'/mzlab_lettori_wasm.js'),m=process.argv.slice(2),n=m.map(()=>0);"
         "const read=(i,o,k)=>{n[i]+=k;const b=Buffer.alloc(k);const fd=fs.openSync(m[i],'r');fs.readSync(fd,b,0,k,o);fs.closeSync(fd);return new Uint8Array(b);};"
         "const info=JSON.parse(w.probe(m.map(x=>path.basename(x)),Float64Array.from(m.map(x=>fs.statSync(x).size)),read));"
         "process.stdout.write(JSON.stringify({info,reads:n}));")


# 3000 points per scan: each injection fills more than the 256 KB the module reads ahead (READ_AHEAD), or the read of sample 0 runs into the others anyway
POINTS = [(2 * k + 1, 100 + k) for k in range(3000)]


def full_scan(out, stem, samples, code=15, scans=40):
    w = Writer()
    for s in range(1, samples + 1):
        w.sample(s, [("scan", POINTS, 1000.0 * (k + 1), 1.0e5) for k in range(scans)],
                 {"Experiment0/ExperimentHeader": header(code, 30.0), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)})
    w.save(out, stem)


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("sonda")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "mod"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "sciex")))
    full_scan(d, "uno", 1)
    full_scan(d, "sei", 6)
    full_scan(d, "pis", 1, code=5, scans=700)
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_mixed_pi.py"), str(d)], check=True, capture_output=True)
    return d


def probe(work, stem):
    return json.loads(run("node", "-e", PROBE, str(work / "mod"), str(work / f"{stem}.wiff"), str(work / f"{stem}.wiff.scan")).stdout)


def test_the_probe_reads_the_blocks_of_sample_0_only(work):
    one, six = probe(work, "uno"), probe(work, "sei")
    assert len(six["info"]["samples"]) == 6 and six["info"]["reasons"] == [], six["info"]
    assert six["reads"][1] == one["reads"][1], (one["reads"], six["reads"])


def test_a_variant_in_another_sample_is_still_said(work):
    assert "variant" in probe(work, "mistopi")["info"]["reasons"]


def test_a_variant_by_its_method_reads_one_window(work):
    """A scan type the engine does not read is known from the method: the first readable block ends the read, however long the run."""
    size = (work / "pis.wiff.scan").stat().st_size
    got = probe(work, "pis")
    assert size > 2 << 20 and got["info"]["reasons"] == ["variant"], (size, got)
    assert got["reads"][1] <= 1 << 20, (size, got["reads"])
