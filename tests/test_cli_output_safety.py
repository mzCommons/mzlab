"""Failure injection for user-visible CLI destinations, independent of volume size."""
import base64
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import zipfile

import pytest
from cargo_util import cli_bin

ROOT = Path(__file__).resolve().parents[1]
MZML = ROOT / "tests/golden/ref/msntree_rotta/msn.mzML"
OLD = b"previous output\n"
# Limit only the CLI, never pytest or the build. Ignore SIGXFSZ so writes
# return an error and exercise recovery rather than killing the process.
LIMIT = """
import os, resource, signal, sys
signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
resource.setrlimit(resource.RLIMIT_FSIZE, (int(sys.argv[1]),) * 2)
os.execv(sys.argv[2], sys.argv[2:])
"""


@pytest.fixture(scope="module")
def binary():
    return str(cli_bin())


# Exercise the real dispatcher, including commands with their own writers.
# Keep arguments local and deterministic, with no vendor data or network.
CASES = {
    "ion simulate": "simulation.json",
    "peak alkanes": "alkanes.mzXML",
    "lib edit": "small.msp --fix",
    "quant union": "targets.csv",
    "quant targets": "--targets targets.csv msn.mzML",
    "quant peptides": f"--targets {ROOT}/tests/data/peptide_panel/list.csv {ROOT}/tests/data/peptide_panel/sample.mzML",
    "search glyco": f"{ROOT}/tests/data/glycopepsearch/run.mzML --fasta {ROOT}/tests/data/glycopepsearch/proteins.fasta",
    "search peptides": f"{ROOT}/tests/data/pepsearch/run.mzML --fasta {ROOT}/tests/data/pepsearch/proteins.fasta",
    "quant proteins": f"{ROOT}/tests/data/pepsearch/run.mzML --fasta {ROOT}/tests/data/pepsearch/proteins.fasta",
    "table pfas": "tablediff/a.mzfeat",
    "table row": "tablediff/a.mzfeat --id 1",
    "table slots": "tablediff/a.mzfeat --id 1",
    "table card": "tablediff/a.mzfeat --id 1",
    "table kinetics": "tablediff/a.mzfeat --id 1",
    "table check": "assignments.csv",
    "table qc": "tablediff/a.mzfeat",
    "table pair": "pair/pos.mzfeat pair/neg.mzfeat",
    "table parent-msn": "polpair/pos.mzfeat",
    "table polpair": "polpair/pos.mzfeat polpair/neg.mzfeat",
    "table diff": "tablediff/a.mzfeat tablediff/b.mzfeat",
    "file sequence": "sequence/synthetic-v66.sld",
    "file functions": "msn.mzML",
    "file index": "msn.mzML",
    "trace image": "pixel.mzML --format png",
    "trace cascade": "msn.mzML",
    "raw masscal": "msn.mzML",
    "raw cache": "msn.mzML",
    "file list": ".",
    "file info": "msn.mzML",
    "file items": "msn.mzML",
    "file method": "msn.mzML",
    "file channels": "msn.mzML",
    "spectrum get": "msn.mzML --scan 1",
    "spectrum list": "msn.mzML",
    "spectrum header": "msn.mzML --scan 1",
    "spectrum ions": "msn.mzML",
    "spectrum injections": "msn.mzML",
    "estimate": "msn.mzML",
    "features": "msn.mzML --notes notes.json",
    "sample table": "msn.mzML",
    "sample export": "samples.json",
    "trace xic": "msn.mzML --mz 100 --ppm 5",
    "peak table": "msn.mzML --auto",
    "peak qc": "msn.mzML --mz 100 --rt 1",
    "raw info": "msn.mzML",
    "raw scan": "msn.mzML --rt 0,1",
    "raw where": "msn.mzML --mz 100",
    "raw xic": "msn.mzML --mz 100 --rt 0,1",
    "raw events": "msn.mzML",
    "raw mdf": "msn.mzML --md 0-0.5",
    "raw ms2": "list msn.mzML",
    "llm tools": "--json",
    "msn lib build": "",
    "msn complete": "RUN/../graph.json",
    "msn compare": "RUN/../graph.json RUN/../graph.json",
    "msn figure": "RUN/../graph.json",
    "msn tree": "msn.mzML",
    "file convert": "",
    "table compare": "tablediff/a.mzfeat --ref s1",
    "quant semi": "tablediff/a.mzfeat --standards standards.csv",
    "quant lipids": f"{ROOT}/tests/data/untargeted/mzmine/tabella_pos.csv --polarity positive --standards lipid_standards.csv",
    "quant carryover": "areas.csv --samples RUN/../samples.json",
    "sample design propose": "msn.mzML",
    "sample design canonical": "design.json",
    "trace chrom": "msn.mzML --id tic",
    "layout check": "layout.json",
    "file figure": "scene.json --format svg",
    "table long": "RUN/../saved.mzflow --kind areas",
    "flow report": "RUN",
    "flow results": "RUN",
    "flow record": "RUN --roles RUN/../samples.json",
    "flow bp4nta": "RUN/../record.json",
    "flow import": f"{ROOT}/tests/data/untargeted/msdial/allineamento.txt --polarity positive",
    "flow save": "RUN --force",
    "flow archive": "RUN --force",
    "flow signals": "RUN/../signals.mzfeatf",
    "flow preview": "signal msn.mzML",
}
# Commands whose --out is a folder: a file already in it stays, and no other file has a final name.
FOLDERS = {
    "flow auto": "msn.mzML",
    "flow batch": "msn.mzML",
    "flow sweep": "msn.mzML --vary gap.rt_tol=0.1,0.2",
    "flow queue": '--job {"name":"a","args":["msn.mzML"]}',
    "flow run": "RUN/plan.json --in RUN/../samples.json --in msn.mzML",
    "flow open": "RUN/../saved.mzflow",
    "layout render": "layout.json msn.mzML",
    "file pack": "msn.mzML",
    "file mzpeak": "msn.mzML",
    "file mgf": "msn.mzML",
    "file mzml": "msn.mzML",
    "file unpack": "RUN/../pack/p.pack.json",
    "file unzip": "msn.zip",
}
# Not run here, with the reason; they write through the same `emit` as the others.
ELSEWHERE = {
    "quant ion-ratio": "needs a set of MRM files",
    "table products": "needs a table with the block of tp.link (table_products_cmd_tests.rs writes one)",
    "raw log": "needs a vendor file",
    "method check": "needs a vendor method",
    "db normative build": "downloads its sources",
    "file fetch": "downloads from an archive (fetch_cmd_tests.rs writes the files, with invented answers)",
}
SMALL = {
    "simulation.json": '{"formula":"C6H12O6","adducts":[{"name":"[M+H]+","percent":100}],"scale":420}',
    "small.msp": "Name: Alpha\nPrecursorMZ: 177.1022\nNum Peaks: 2\n60.5 10\n50.5 100\n",
    "standards.csv": "id,conc\n1,10\n2,20\n",
    "samples.json": '{"schema":"samples/1","columns":[],"samples":[{"file":"a.mzML","sha256":"","sub_sample":"","kind":"sample",'
                    '"blank_kind":null,"time":null,"time_unit":"min","time_min":null,"time_confirmed":false,"series":"","replicate":1,'
                    '"concentration":null,"concentration_unit":null,"injection_order":1,"istd":false,"note":"","compound":"",'
                    '"sample_id":"","polarity":null,"matrix":"","batch":"","acquired":null,"group":"","reinjection":false,"extra":{}}]}',
    "lipid_standards.csv": "id,class,conc,unit\n1,PC,10,nM\n",
    "areas.csv": "file,id,area,state\nmsn.mzML,1,10,detected\n",
    "design.json": '{"schema":"design/1","conditions":[{"name":"a","replicates":3,"levels":{}}],"reference":null,'
                   '"comparisons":[],"factors":[],"batches":[]}',
    "layout.json": '{"schema":"layout/1","name":"x","panels":[{"type":"chrom"}]}',
    "assignments.csv": "name,formula,ion,mz\nAlpha,CH4,[M+H]+,unknown\n",
    "scene.json": '{"dpi":300,"scene":{"width":600,"height":300,"background":null,"primitives":[{"Polyline":'
                  '{"points":[[12,90],[36,24]],"width":1,"color":[0,0,0]}}]}}',
}


@pytest.fixture(scope="module")
def flow_run(binary, tmp_path_factory):
    """The run folder of one small Flow batch, with what the other commands make from it beside it."""
    base = tmp_path_factory.mktemp("flow")
    shutil.copy(MZML, base / "msn.mzML")

    def cli(*args):
        env = dict(os.environ, MZLAB_CACHE=str(base / "cache"))
        return subprocess.run([binary, *args], cwd=base, env=env, check=True, capture_output=True).stdout
    cli("flow", "batch", "msn.mzML", "--out", "batch")
    group = base / "batch/g1"
    shutil.copy(next((group / "run").glob("*.mzfeatf")), group / "signals.mzfeatf")
    cli("flow", "save", str(group / "run"), "--out", str(group / "saved.mzflow"))
    cli("file", "pack", "msn.mzML", "--name", "p", "--out", str(group / "pack"))
    (group / "graph.json").write_bytes(cli("msn", "graph", "msn.mzML"))
    (group / "record.json").write_bytes(cli("flow", "record", str(group / "run"), "--roles", str(group / "samples.json")))
    return group / "run"


def filled(words, run):
    return [w.replace("RUN", str(run), 1) if w.startswith("RUN") else w for w in words.split()]


def alkane_run():
    """An invented GC run as mzXML: three n-alkanes (C10, C11, C12), each a peak of 57, 71, 85 and the molecular ion."""
    scans = []
    for k in range(300):
        t = 0.01 * k
        h = 10.0 + sum(1e5 * math.exp(-((t - c) / 0.02) ** 2) for c in (0.5, 1.5, 2.5))
        molecule = 14.01565 * (10 + min(2, int(t))) + 2.01565
        ions = [(43.0, 0.9), (57.0, 1.0), (71.0, 0.6), (85.0, 0.4), (99.0, 0.12), (molecule, 0.03)]
        peaks = base64.b64encode(b"".join(struct.pack(">2f", mz, h * y) for mz, y in ions)).decode()
        scans.append(f'<scan num="{k + 1}" msLevel="1" peaksCount="{len(ions)}" polarity="+" retentionTime="PT{t * 60:.1f}S">'
                     f'<peaks precision="32" byteOrder="network" pairOrder="m/z-int">{peaks}</peaks></scan>')
    return f'<mzXML><msRun scanCount="{len(scans)}">{"".join(scans)}</msRun></mzXML>'


def small_files(folder):
    for name, text in SMALL.items():
        (folder / name).write_text(text)
    with zipfile.ZipFile(folder / "msn.zip", "w") as z:
        z.write(MZML, "msn.mzML")


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits and directory permissions")
@pytest.mark.parametrize("mode", ["short", "readonly"])
@pytest.mark.parametrize("command", CASES)
def test_keep_previous_output(binary, flow_run, tmp_path, command, mode):
    if mode == "readonly" and os.geteuid() == 0:
        pytest.skip("root can write through directory permissions")
    folder = tmp_path / "results"
    folder.mkdir()
    data = ROOT / "crates/mzlab-feat/tests/data"
    if command == "file sequence":
        data = ROOT / "crates/mzlab-cli/tests/data"
    words = filled(CASES[command], flow_run)
    args = command.split() + [str(data / x) if "/" in x and not x.startswith("/") else x for x in words]
    small_files(tmp_path)
    shutil.copy(MZML, tmp_path / "msn.mzML")
    if command == "trace image":
        # Give the first scan a stage position so the PNG writer reaches the destination.
        pixel = ('<scan><cvParam cvRef="IMS" accession="IMS:1000050" name="position x" value="1"/>'
                 '<cvParam cvRef="IMS" accession="IMS:1000051" name="position y" value="1"/>')
        (tmp_path / "pixel.mzML").write_text(MZML.read_text().replace("<scan>", pixel, 1))
    if command == "peak alkanes":
        (tmp_path / "alkanes.mzXML").write_text(alkane_run())
    if command.startswith("quant "):
        (tmp_path / "targets.csv").write_text("id,mz,rt,rt_min,rt_max\n1,100,1,0,2\n")
    target = folder / "previous.json"
    if command == "msn lib build":
        manifest = tmp_path / "manifest.tsv"
        manifest.write_text("id\tneutral_formula\texpected_adduct\tfile\n" + "".join(
            f"STD-{i}\tC14H14N3O5\t[M+H]+\tmsn.mzML\n" for i in range(16)))
        args.append(str(manifest))
    elif command == "file convert":
        src = tmp_path / "sample.mzXML"
        src.write_text('<mzXML><msRun scanCount="1"><scan num="1" msLevel="1" peaksCount="2" '
                       'polarity="+" retentionTime="PT2S"><peaks precision="32" byteOrder="network" '
                       'pairOrder="m/z-int">QsgAAEL6AABDSAAAQiAAAA==</peaks></scan></msRun></mzXML>')
        args.append(str(src))
        target = folder / "converted"
    convert = command == "file convert"
    argv = [binary, *args, "--out", str(target)]
    if command == "msn figure":   # --out is the stem of STEM.svg and STEM.html
        target = folder / "previous.svg"
        argv[-1] = str(folder / "previous")
    # Avoid limiting the index/cache writes that precede --out. For these
    # commands inject ENOSPC at the destination only, through a device.
    device = mode == "short" and command not in {"file convert", "msn lib build", "llm tools", "flow save", "flow archive"}
    env = dict(os.environ, MZLAB_CACHE=str(tmp_path / "cache"))
    if device:
        if not Path("/dev/full").is_char_device():
            pytest.skip("requires /dev/full")
        target.symlink_to("/dev/full")
    elif not convert:
        target.write_bytes(OLD)
    if mode == "readonly":
        folder.chmod(0o555)
    elif not device:
        argv = [sys.executable, "-c", LIMIT, "65536" if command == "msn lib build" else "2048", *argv]
    try:
        result = subprocess.run(argv, cwd=tmp_path, env=env, capture_output=True, text=True)
    finally:
        folder.chmod(0o755)
    assert result.returncode == 6, (result.stdout[-500:], result.stderr[-500:])
    assert str(target) in result.stderr + result.stdout
    if device:
        assert target.is_symlink()
    elif convert:
        assert not list(target.glob("*.mzML"))
    else:
        assert target.read_bytes() == OLD
    assert not list(folder.rglob("*.part"))


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits and directory permissions")
@pytest.mark.parametrize("mode", ["short", "readonly"])
@pytest.mark.parametrize("command", FOLDERS)
def test_a_folder_that_cannot_be_written(binary, flow_run, tmp_path, command, mode):
    if mode == "readonly" and os.geteuid() == 0:
        pytest.skip("root can write through directory permissions")
    shutil.copy(MZML, tmp_path / "msn.mzML")
    small_files(tmp_path)
    folder = tmp_path / "results"
    folder.mkdir()
    (folder / "previous.json").write_bytes(OLD)
    argv = [binary, *command.split(), *filled(FOLDERS[command], flow_run), "--out", str(folder)]
    if mode == "readonly":
        folder.chmod(0o555)
    else:
        argv = [sys.executable, "-c", LIMIT, "64", *argv]
    try:
        result = subprocess.run(argv, cwd=tmp_path, env=dict(os.environ, MZLAB_CACHE=str(tmp_path / "cache")), capture_output=True, text=True)
    finally:
        folder.chmod(0o755)
    assert result.returncode == 6, (result.stdout[-500:], result.stderr[-500:])
    assert "err.cli.out" in result.stderr or "err.run.output" in result.stderr
    assert (folder / "previous.json").read_bytes() == OLD
    # the lock of a run is empty and stays: it is no output
    assert [f.name for f in folder.rglob("*") if f.is_file() and f.name != "run.lock"] == ["previous.json"]


def test_a_plan_written_again_keeps_the_old_one(binary, flow_run, tmp_path):
    """`flow auto` over the plan a person may have edited: a disk that fills up leaves it whole."""
    shutil.copy(MZML, tmp_path / "msn.mzML")
    argv = [binary, "flow", "auto", "msn.mzML", "--out", "plans"]
    env = dict(os.environ, MZLAB_CACHE=str(tmp_path / "cache"))
    subprocess.run(argv, cwd=tmp_path, env=env, check=True, capture_output=True)
    plan = tmp_path / "plans/g1/mzflow.json"
    plan.write_bytes(OLD)
    if os.name != "posix":
        pytest.skip("POSIX file limits")
    result = subprocess.run([sys.executable, "-c", LIMIT, "64", *argv], cwd=tmp_path, env=env, capture_output=True, text=True)
    assert result.returncode == 6, result.stderr[-500:]
    assert plan.read_bytes() == OLD
    assert not list((tmp_path / "plans").rglob("*.part"))


def test_every_command_with_an_output_is_here(binary):
    rows = json.loads(subprocess.check_output([binary, "commands", "--json"]))["commands"]
    here = (*CASES, *FOLDERS, *ELSEWHERE)
    missing = [r["synopsis"] for r in rows if "--out " in r["synopsis"] and not r["synopsis"].removeprefix("mzlab-cli ").startswith(here)]
    assert not missing, f"add each to CASES or FOLDERS: {missing}"


def test_catalog_advertises_output_errors(binary):
    rows = json.loads(subprocess.check_output([binary, "commands", "--json"]))["commands"]
    outputs = [row for row in rows if "--out " in row["synopsis"]]
    assert outputs
    # Compact rows omit exit codes when they match the default (+6 for --out).
    assert not [row["synopsis"] for row in outputs if "6" not in row.get("exit_codes", "6")]


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits")
def test_mcp_plan_short_write(binary, tmp_path):
    plans = tmp_path / "plans"
    plans.mkdir()
    target = plans / "test.json"
    target.write_bytes(OLD)
    request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "plan_propose",
                          "arguments": {"name": "test", "plan": {"note": "x" * 8192}}}}
    argv = [sys.executable, "-c", LIMIT, "2048", binary, "mcp", "--root", str(tmp_path)]
    response = subprocess.check_output(argv, input=json.dumps(request) + "\n", text=True)
    reply = json.loads(response)["result"]
    assert reply["isError"]
    error = json.loads(reply["content"][0]["text"])
    assert reply["_meta"]["mzlab"]["exit_code"] == error["code"] == 6
    assert error["error_key"] == "err.cli.out"
    assert Path(error["params"]["path"]) == target
    assert target.read_bytes() == OLD
    assert not list(plans.glob("*.part"))


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits")
@pytest.mark.parametrize("existing", [True, False])
def test_flow_sheet_short_write_preserves_destination(binary, flow_run, tmp_path, existing):
    target = tmp_path / "methods.xlsx"
    command = [binary, "flow", "report", str(flow_run), "--sheet", str(target)]
    if existing:
        target.write_bytes(OLD)
    result = subprocess.run([sys.executable, "-c", LIMIT, "64", *command], capture_output=True, text=True)
    assert result.returncode == 6, result.stderr
    assert str(target) in result.stderr
    if existing:
        assert target.read_bytes() == OLD
    else:
        assert not target.exists()
    assert not list(tmp_path.glob("*.part"))
    subprocess.run(command, check=True)
    assert zipfile.is_zipfile(target)
