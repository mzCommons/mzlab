"""Parity of the readers: the mzML that a readers module (.wasm, `to_mzml`, what the site writes in OPFS) gives for a dataset is byte for byte the one `mzlab-cli file convert` writes
(what the desktop app writes). One synthetic dataset per family (no laboratory data): Python generators for mzxml, agilent, waters, shimadzu, sciex; the Rust example `synthetic`
(crates/mzlab-lettori/examples, the writers of the reader tests) for thermo, bruker, andi. The modules run in Node (wasm-bindgen --target nodejs). Needs the wasm32 target and wasm-bindgen-cli (the version of Cargo.lock); without them the test is skipped,
with MZLAB_GOLDEN_STRICT=1 it fails."""
import base64
import hashlib
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import zlib
from pathlib import Path

import pytest
from cargo_util import cli_bin, example_argv, installed, tools_missing, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
STRICT = os.environ.get("MZLAB_GOLDEN_STRICT") == "1" or bool(os.environ.get("GITHUB_ACTIONS"))   # in CI a leg that cannot run fails


def need(ok, why):
    if not ok:
        if STRICT:
            pytest.fail(why)
        pytest.skip(why)


def run(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, **kw)


@pytest.fixture(scope="module")
def tools(tmp_path_factory):
    missing = tools_missing()
    need(not missing, f"{', '.join(missing)} missing")
    need("wasm32-unknown-unknown" in run(["rustup", "target", "list", "--installed"]).stdout, "wasm32-unknown-unknown missing")
    if not installed("-p", "mzlab-cli"):
        b = run(["cargo", "build", "--release", "--locked", "-p", "mzlab-cli"])
        assert b.returncode == 0, b.stderr[-2000:]
    return {"cli": cli_bin(), "tmp": tmp_path_factory.mktemp("parita")}


_packages = {}


def package(tools, fam):
    """The module of the family, built as the site builds it (no wasm-opt: it does not change what the code computes) and packed for Node."""
    if fam not in _packages:
        module = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", fam)   # the copy of this family, not target/'s
        out = tools["tmp"] / f"pkg_{fam}"
        w = run(["wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(out), str(module)])
        assert w.returncode == 0, w.stderr[-2000:]
        _packages[fam] = out
    return _packages[fam]


def members(p: Path):
    """(logical name, file) of a dataset as `crates/mzlab-cli/src/flow_set.rs` `members` gives them: a folder leads its names, a .wiff brings its .wiff.scan, an .imzML its .ibd."""
    if p.is_dir():
        def walk(d, prefix):
            for e in sorted(d.iterdir()):
                n = f"{prefix}/{e.name}"
                if e.is_dir():
                    yield from walk(e, n)
                else:
                    yield n, e
        return list(walk(p, p.name))
    out = [(p.name, p)]
    if p.name.lower().endswith(".wiff") and (p.parent / (p.name + ".scan")).is_file():
        out.append((p.name + ".scan", p.parent / (p.name + ".scan")))
    if p.suffix.lower() == ".imzml":
        out.append((p.stem + ".ibd", p.with_suffix(".ibd")))
    if p.suffix == ".dat":
        out += [(q.name, q) for q in (p.with_suffix(e) for e in (".scn", ".exp", ".env")) if q.is_file()]
    if p.suffix == ".run":
        out += [(p.stem + e, p.with_suffix(e)) for e in (".raw", ".cal")]
    if p.suffix == ".FFC":
        out += [(p.stem + e, p.with_suffix(e)) for e in (".FFT", ".mzcal")]
    return out


def sha(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


# the open formats are one module of the page, the Bruker runs, UIMF and T2D another
MODULE = {**dict.fromkeys(("mzxml", "andi", "hdf5", "mzpeak"), "aperti"), "isodat": "traces", "element": "thermo", "jcamp": "misc", "exchange": "misc", "peak-text": "misc", "axima": "misc", "fastflight": "misc", "hiden": "misc", "brukerftms": "misc", **dict.fromkeys(("iontof", "rare", "leco", "waters-uep"), "misc"), **dict.fromkeys(("brukerbaf", "brukerflex", "brukeryep", "uimf", "t2d", "xms", "sms", "bruker_mini"), "bruker")}


def da_wasm(tools, fam, ds: Path, zstd: bool = False, **more) -> bytes:
    piano = tools["tmp"] / f"piano_{fam}.json"
    out = tools["tmp"] / f"wasm_{fam}.mzML"
    piano.write_text(json.dumps({"members": [{"name": n, "path": str(f)} for n, f in members(ds)], "out": str(out), **more}))
    r = run(["node", str(ROOT / "tests/lettori_parita_node.js"), str(package(tools, MODULE.get(fam, fam))), str(piano), *([str(package(tools, "zstd"))] if zstd else [])])
    assert r.returncode == 0, r.stderr[-2000:]
    return out.read_bytes()


def da_cli(tools, fam, ds: Path, *extra: str, code: int = 0) -> bytes:
    """The mzML the CLI writes; `code` 3 for a cut dataset (written, with the scans missing named on stderr)."""
    out = tools["tmp"] / f"cli_{fam}"
    r = run([str(tools["cli"]), "file", "convert", str(ds), "--out", str(out), "--fresh", "--workers", "1", *extra])
    assert r.returncode == code, r.stdout[-1500:] + r.stderr[-1500:]
    if code == 3:
        assert "partial read, " in r.stderr, r.stderr[-1500:]
    files = sorted(out.glob("*.mzML"))
    assert len(files) == 1, files
    return files[0].read_bytes()


# ---- the synthetic datasets (one sample each) ----

def b64(b):
    return base64.b64encode(b).decode()


def mzxml(path: Path, n=40):
    """n MS1 scans, 64-bit big-endian peaks in zlib, with the <index> (as tests_e2e/e2e_lettori_modulo.py writes it)."""
    text = ('<?xml version="1.0" encoding="ISO-8859-1"?>\n<mzXML xmlns="http://sashimi.sourceforge.net/schema_revision/mzXML_3.2"><msRun scanCount="%d" startTime="PT0S" endTime="PT%dS">\n' % (n, 3 * n)
            + '<parentFile fileName="campione.raw" fileType="RAWData" fileSha1="0123456789abcdef0123456789abcdef01234567"/><msInstrument msInstrumentID="1"><msManufacturer category="msManufacturer" value="Test"/>'
            + '<msModel category="msModel" value="Modello X"/></msInstrument>\n')
    pos = []
    for k in range(n):
        mz = [100 + 0.37 * i + 0.001 * (i % 7) for i in range(30)]
        it = [1000 * (1 + math.sin(i + k)) ** 2 + 50 for i in range(30)]
        z = zlib.compress(b"".join(struct.pack(">dd", a, b) for a, b in zip(mz, it)))
        pos.append(len(text.encode("latin-1")))
        text += ('<scan num="%d" msLevel="1" peaksCount="30" polarity="+" scanType="Full" centroided="0" retentionTime="PT%.1fS" totIonCurrent="%r">' % (k + 1, 3.0 * k, sum(it))
                 + '<peaks precision="64" byteOrder="network" contentType="m/z-int" compressionType="zlib" compressedLen="%d">%s</peaks></scan>\n' % (len(z), b64(z)))
    text += "</msRun>\n"
    ix = len(text.encode("latin-1"))
    text += '<index name="scan">' + "".join('<offset id="%d">%d</offset>' % (i + 1, o) for i, o in enumerate(pos)) + '</index>\n<indexOffset>%d</indexOffset>\n</mzXML>\n' % ix
    path.write_bytes(text.encode("latin-1"))
    return path


def create(fam: str, d: Path) -> Path:
    d.mkdir(parents=True, exist_ok=True)
    if fam == "mzxml":
        return mzxml(d / "campione.mzXML")
    if fam == "agilent":
        import agilent_sintetico
        return agilent_sintetico.write(d, "synt.D", 60)
    if fam == "waters":
        import waters_sintetico
        return waters_sintetico.write(d, "synt.raw", 40)
    if fam == "shimadzu":
        import shimadzu_sintetico
        p = d / "synt.qgd"
        p.write_bytes(shimadzu_sintetico.qgd(12)[0])
        return p
    if fam == "sciex":
        r = run([sys.executable, str(ROOT / "tools/wiff_grande.py"), str(d), "--name", "synt", "--samples", "1", "--scans", "60", "--points", "200"])
        assert r.returncode == 0, r.stderr[-1500:]
        return d / "synt.wiff"
    if fam in SYNTHETIC_RUST:
        synthetic(d.parent)
        return d.parent / "synthetic" / SYNTHETIC_RUST[fam]
    raise AssertionError(fam)


SYNTHETIC_RUST = {"thermo": "thermo/synt.raw", "thermo_damaged": "thermo_damaged/damaged.raw", "bruker": "bruker/synt.d", "bruker_tagliato": "bruker_tagliato/tagliato.d", "bruker_damaged": "bruker_damaged/damaged.d", "bruker_mobility": "bruker_mobility/ramp.d", "bruker_mini": "bruker_mini/synt.d", "andi": "andi/synt.cdf"}


def synthetic(base: Path):
    """Runs the example that writes the Thermo, Bruker and ANDI datasets (once per test run)."""
    if not (base / "synthetic").exists():
        r = run(example_argv("mzlab-lettori", "synthetic", str(base / "synthetic"), features="tutte"))
        assert r.returncode == 0, r.stderr[-2000:]


@pytest.mark.parametrize("fam", ["mzxml", "agilent", "waters", "shimadzu", "sciex", "thermo", "bruker", "bruker_mini", "andi"])
def test_module_mzml_equals_the_cli_one(tools, fam):
    ds = create(fam, tools["tmp"] / f"in_{fam}")
    cli = da_cli(tools, fam, ds)
    wasm = da_wasm(tools, fam, ds)
    assert sha(wasm) == sha(cli), (fam, len(wasm), len(cli), first_diff(wasm, cli))


@pytest.mark.parametrize("name", ["synth.mzMLb", "synth_contiguous.mzMLb", "synth_bigendian.mzMLb", "synth_many_chunks.mzMLb", "synth_zstd.mzMLb", "synth.mz5", "synth_plain.mz5"])
def test_mzmlb_module_mzml_equals_the_cli_one(tools, name):
    """MZMLB-READ: the h5py files of crates/mzlab-lettori/tests/data/hdf5 (chunked and filtered, contiguous, big-endian, hundreds of chunks) and the mz5 ones give the same mzML from the `aperti` module (the site) and `mzlab-cli file convert` (the app and the CLI), byte for byte."""
    ds = ROOT / "crates/mzlab-lettori/tests/data/hdf5" / name
    cli = da_cli(tools, f"hdf5_{ds.stem}_{ds.suffix[1:]}", ds)
    wasm = da_wasm(tools, "hdf5", ds, zstd=name == "synth_zstd.mzMLb")   # the zstd chunks go to the module `zstd`, as the page loads it
    assert cli.count(b"<spectrum ") == (2 if name == "synth_plain.mz5" else 3)
    assert sha(wasm) == sha(cli), (name, len(wasm), len(cli), first_diff(wasm, cli))


@pytest.mark.parametrize("name", ["synth_point.mzpeak", "synth_chunked.mzpeak", "synth_future.mzpeak", "synth_zstd.mzpeak", "synth_grid.mzpeak", "synth_mobility.mzpeak", "synth_aux.mzpeak"])
def test_mzpeak_module_mzml_equals_the_cli_one(tools, name):
    """MZPEAK-READ: the pyarrow archives of crates/mzlab-lettori/tests/data/mzpeak (point layout with null marking, chunk layout, the grid encoding, a version this reader was not written for) give the same mzML from the `aperti` module (the site) and `mzlab-cli file convert` (the app and the CLI), byte for byte."""
    ds = ROOT / "crates/mzlab-lettori/tests/data/mzpeak" / name
    cli = da_cli(tools, f"mzpeak_{ds.stem}", ds)
    wasm = da_wasm(tools, "mzpeak", ds, zstd=name == "synth_zstd.mzpeak")
    assert cli.count(b"<spectrum ") == 4
    assert sha(wasm) == sha(cli), (name, len(wasm), len(cli), first_diff(wasm, cli))


def test_the_uv_spectra_of_an_mzpeak_are_the_same_in_the_module_and_the_cli(tools):
    """MZPEAK-UV: the optical spectra (`wavelength_spectra_*`) follow the scans in the mzML of the page, which always asks for them, and in the one of `--set conv.dad=true`, byte for byte."""
    ds = ROOT / "crates/mzlab-lettori/tests/data/mzpeak/synth_uv.mzpeak"
    cli = da_cli(tools, "mzpeak_uv", ds, "--set", "conv.dad=true")
    wasm = da_wasm(tools, "mzpeak", ds)
    assert (cli.count(b"<spectrum "), cli.count(b"MS:1000617")) == (9, 5)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


METH_MS = r'''"ms":{"settings":[{"id":"method_duration","label":"Method Duration (min)","values":[30],"unit":"min"},{"id":"use_lock_masses","label":"Use Lock Masses","value":"Off"},{"id":"stepped_energies","label":"Stepped Energies","values":[20,35,60]}],"periods":[{"experiments":[{"index":1,"type":"MasterScan","ms_level":1,"mz":[150,800],"resolution":60000,"polarity":"Positive","parameters":[{"id":"MSn Level","value":1},{"id":"Orbitrap Resolution","value":60000},{"id":"Maximum Injection Time","value":100,"unit":"ms"}]},{"index":2,"type":"ddMSnScan","ms_level":2,"resolution":22500,"isolation_mz":1.5,"nce":[20,35,60],"parameters":[{"id":"MSn Level","value":2},{"id":"Isolation Window","value":1.5,"unit":"m/z"},{"id":"Orbitrap Resolution","value":22500}]}]}]}'''


def test_a_meth_with_a_fusion_summary_gives_the_same_method_in_the_module_and_the_cli(tools):
    """METH-MEM-PARITY: a synthetic `.meth` (`tools/meth_sintetico.py`: Fusion summary, stepped energies, global settings) gives the same mzML, so the same `method/1` in its run, from the thermo module and from `mzlab-cli file convert` (the app calls the same core); `file method` reads the experiments of the summary."""
    import meth_sintetico
    ds = meth_sintetico.write(tools["tmp"] / "in_meth" / "fusion.meth")
    cli = da_cli(tools, "meth", ds)
    wasm = da_wasm(tools, "thermo", ds)
    assert cli.count(b"<spectrum ") == 0 and b"thermo-meth" in cli
    # the `ms` section of `method/1`, fixed: a change of the summary decoder that alters its bytes fails here (the Rust leg holds the same text)
    assert METH_MS in cli.replace(b"&quot;", b'"').decode().replace("&amp;", "&")
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
    r = run([str(tools["cli"]), "file", "method", str(ds)])
    assert r.returncode == 0, r.stderr[-1500:]
    assert '"mz_range":[150,800]' in r.stdout, r.stdout[:800]


def test_a_numpress_mzml_with_param_groups_is_written_as_the_native_reader_writes_it(tools):
    """The example `synthetic` opens the grouped numpress mzML with the native reader and writes the mzML it gives (`native.mzML`); the module must write the same bytes."""
    synthetic(tools["tmp"])
    d = tools["tmp"] / "synthetic" / "numpress_groups"
    wasm = da_wasm(tools, "aperti", d / "grouped.mzML")
    native = (d / "native.mzML").read_bytes()
    assert b"MS:1000129" in native and b"MS:1002314" not in native
    assert sha(wasm) == sha(native), (len(wasm), len(native), first_diff(wasm, native))


@pytest.mark.parametrize("line", ["", "$$ Cal Modification 1: -0.02,1.0,T0\r\n"])
def test_waters_index_marks_equal_the_cli(tools, line):
    """A folder with the index marks set both ways (0x18 scans get the polynomial of `_HEADER.TXT`, 0x4C scans keep the stored m/z; a flag bit above the 22-bit count), also with the calibration changed after the run (`Cal Modification`; the numbers are in `waters_flags.rs`): the module and `mzlab-cli file convert` write the same mzML, byte for byte."""
    import waters_sintetico
    ds = waters_sintetico.write_flags(tools["tmp"] / f"in_waters_flags_{len(line)}")
    with (ds / "_HEADER.TXT").open("ab") as f:
        f.write(line.encode())
    cli = da_cli(tools, f"waters_flags_{len(line)}", ds)
    wasm = da_wasm(tools, "waters", ds)
    assert cli.count(b"<spectrum ") == 40
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


@pytest.mark.parametrize("writer, said", [("write_lockmass", b"lock mass correction"), ("write_sir", b"SIM SIC Q1=163 "), ("write_temperature", b"temperature correction")])
def test_waters_lock_mass_and_sir_equal_the_cli(tools, writer, said):
    """Continuum scans stored as measured with their lock spray reference, a SIR function and a run asking for the temperature correction (`waters_sintetico`): both faces write them alike, byte for byte."""
    import waters_sintetico
    ds = getattr(waters_sintetico, writer)(tools["tmp"] / f"in_waters_{writer}")
    cli, wasm = da_cli(tools, f"waters_{writer}", ds), da_wasm(tools, "waters", ds)
    assert said in cli and sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_waters_ambiguous_index_with_unknown_mark_equals_the_cli(tools):
    """15 rows per index (330 bytes, a size that fits both row variants) with the mark byte of every row set to an unknown 0x1C: the offsets pick the variant, so both faces write the 30 scans (never 0) with the notice, byte for byte."""
    import waters_sintetico
    ds = waters_sintetico.write_flags(tools["tmp"] / "in_waters_ambiguous", n=15)
    for f in ("_FUNC001.IDX", "_FUNC002.IDX"):
        b = bytearray((ds / f).read_bytes())
        assert len(b) == 330
        for k in range(0, len(b), 22):
            b[k + 7] = 0x1C
        (ds / f).write_bytes(bytes(b))
    cli = da_cli(tools, "waters_ambiguous", ds)
    wasm = da_wasm(tools, "waters", ds)
    assert cli.count(b"<spectrum ") == 30
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_waters_function_without_its_dat_equals_the_cli(tools):
    """The folder of the index marks without `_FUNC002.DAT`: both faces write the 20 scans of function 1, byte for byte, and `conversion/1` counts 20 of 40 with the key of the missing member (`Reader::losses` of the Waters reader)."""
    import waters_sintetico
    ds = waters_sintetico.write_flags(tools["tmp"] / "in_waters_senza_dat")
    (ds / "_FUNC002.DAT").unlink()
    cli = da_cli(tools, "waters_senza_dat", ds, code=3)
    wasm = da_wasm(tools, "waters", ds)
    assert cli.count(b"<spectrum ") == 20
    assert b"warn.file.memberMissing" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def _waters_damaged(ds, part):
    """One part of the folder of the index marks damaged, the rest whole; returns the spectra the reader keeps and the cause conversion/1 names."""
    if part == "record":
        # scan 2 of function 1 (24-byte scans): an intensity word with an exponent and without its leading bit
        b = bytearray((ds / "_FUNC001.DAT").read_bytes())
        b[24:28] = ((1 << 22) | 1).to_bytes(4, "little")
        (ds / "_FUNC001.DAT").write_bytes(bytes(b))
        return 39, b"warn.waters.damaged"
    if part == "index":
        # cut inside the last row: the rows before it still read, only that scan is lost
        (ds / "_FUNC002.IDX").write_bytes((ds / "_FUNC002.IDX").read_bytes()[:-5])
        return 39, b"warn.file.truncated"
    if part == "list":
        (ds / "_FUNCTNS.INF").write_bytes((ds / "_FUNCTNS.INF").read_bytes()[:416])
    else:
        head = (ds / "_HEADER.TXT").read_bytes()
        # the line of function 1, whose scans are stored uncalibrated; function 2 is stored calibrated and needs none
        (ds / "_HEADER.TXT").write_bytes(head[: head.index(b"Cal Function 1") + 22])
    return 20, b"warn.waters.damaged"


@pytest.mark.parametrize("part", ["record", "index", "list", "calibration"])
def test_waters_damaged_part_equals_the_cli(tools, part):
    """The folder of the index marks with one part damaged (a record, an index cut inside a row, a function list cut at a whole record, a calibration line
    cut): both faces leave out what cannot be read, write the rest byte for byte, and `conversion/1` names the cause (`warn.file.truncated` for the cut
    index, whose whole rows still read; `warn.waters.damaged` otherwise)."""
    import waters_sintetico
    ds = waters_sintetico.write_flags(tools["tmp"] / f"in_waters_{part}")
    n, cause = _waters_damaged(ds, part)
    cli = da_cli(tools, f"waters_{part}", ds, code=3)
    wasm = da_wasm(tools, "waters", ds)
    assert cli.count(b"<spectrum ") == n
    assert cause in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


@pytest.mark.parametrize("name, spectra, cause", [("bruker_damaged", 2, b"warn.bruker.noCalibration"), ("bruker_tagliato", 3, b"warn.file.brukerCutBin")])
def test_a_partial_bruker_folder_equals_cli(tools, name, spectra, cause):
    """A `.d` of three frames whose middle one names an absent m/z calibration, and one whose `analysis.tdf_bin` ends inside the fourth of five frames: both faces
    write the whole frames, byte for byte, and the conversion/1 of both names the cause of the partial read."""
    ds = create(name, tools["tmp"] / f"in_{name}")
    cli = da_cli(tools, name, ds, code=3)
    wasm = da_wasm(tools, "bruker", ds)
    assert cli.count(b"<spectrum ") == spectra
    assert cause in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_bruker_with_ion_mobility_equals_cli(tools):
    """A PASEF `.d` with the constants of its mobility ramp: the mzML of both faces holds the 1/K0 of every point, byte for byte."""
    ds = create("bruker_mobility", tools["tmp"] / "in_bruker_mobility")
    cli = da_cli(tools, "bruker_mobility", ds)
    wasm = da_wasm(tools, "bruker", ds)
    assert cli.count(b'"MS:1003008"') == cli.count(b"<spectrum ") > 1
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_thermo_damaged_units_equal_the_cli(tools):
    """A `.raw` with one of every damaged unit (an unreadable controller before the MS one, an unreadable analog controller, a scan pointing past the end,
    a record that does not decode): both faces write the 12 scans, the damaged two without points, byte for byte, and conversion/1 names `warn.raw.damaged`."""
    ds = create("thermo_damaged", tools["tmp"] / "in_thermo_damaged")
    cli = da_cli(tools, "thermo_damaged", ds, code=3)
    wasm = da_wasm(tools, "thermo", ds)
    assert cli.count(b"<spectrum ") == 12
    assert b"warn.raw.damaged" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


@pytest.mark.parametrize("membro", ["MSScan.bin", "MSPeak.bin"])
def test_cropped_agilent_equals_the_cli(tools, membro):
    """A `.D` whose index or points file ends inside the last of 60 scans: both faces write the 59 whole scans, byte for byte."""
    import agilent_sintetico
    ds = agilent_sintetico.write(tools["tmp"] / f"in_agilent_{membro}", "synt.D", 60)
    f = ds / "AcqData" / membro
    f.write_bytes(f.read_bytes()[:-7])
    cli = da_cli(tools, "agilent", ds, code=3)
    wasm = da_wasm(tools, "agilent", ds)
    assert cli.count(b"<spectrum ") == 59
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_one_undecodable_agilent_scan_is_left_out_on_both_faces(tools):
    """A `.D` of 60 scans whose 31st has a non-finite intensity: the other 59 load, that one stays in the list with no points and is counted as
    damaged (exit 3 and `warn.file.damaged` on the CLI), byte for byte the same mzML from the module."""
    import agilent_sintetico
    ds = agilent_sintetico.write(tools["tmp"] / "in_agilent_damaged", "synt.D", 60)
    f = ds / "AcqData" / "MSPeak.bin"
    b = bytearray(f.read_bytes())
    # 68-byte head, then per scan 4 m/z and 4 intensities as f64: the first intensity of scan 31
    at = 68 + 30 * 64 + 32
    b[at:at + 8] = struct.pack("<d", float("nan"))
    f.write_bytes(bytes(b))
    out = tools["tmp"] / "cli_damaged"
    r = run([str(tools["cli"]), "file", "convert", str(ds), "--out", str(out), "--fresh", "--workers", "1"])
    assert r.returncode == 3, r.stderr[-1500:]
    assert "partial read, 59 of 60 scans (warn.file.damaged)" in r.stderr, r.stderr[-1500:]
    cli = next(out.glob("*.mzML")).read_bytes()
    wasm = da_wasm(tools, "agilent", ds)
    assert cli.count(b"<spectrum ") == 60
    assert cli.count(b'defaultArrayLength="0"') == 1
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_one_damaged_agilent_index_record_is_left_out_on_both_faces(tools):
    """A `.D` of 60 scans whose 31st index record has no time, and an old `.D` of 60 `data.ms` records whose 31st does not frame: the good records load,
    the damaged ones are left out and counted (exit 3 and `warn.agilent.damaged` on the CLI), byte for byte the same mzML from the module."""
    import agilent_sintetico
    ds = agilent_sintetico.write(tools["tmp"] / "in_agilent_badrec", "synt.D", 60)
    f = ds / "AcqData" / "MSScan.bin"
    b = bytearray(f.read_bytes())
    at = 160 + 30 * agilent_sintetico.REC.size + 12      # ScanTime of the 31st record
    b[at:at + 8] = struct.pack("<d", float("nan"))
    f.write_bytes(bytes(b))
    old = agilent_sintetico.write_old(tools["tmp"] / "in_agilent_badms", "vecchia.D", 60)
    g = old / "data.ms"
    m = bytearray(g.read_bytes())
    at = 0x140
    for _ in range(30):                                     # each record starts with its length in 16-bit words
        at += 2 * struct.unpack(">H", m[at:at + 2])[0]
    m[at:at + 2] = struct.pack(">H", 999)                   # the 31st does not frame: the next one cannot be found
    g.write_bytes(bytes(m))
    for d, read in ((ds, 59), (old, 30)):
        out = tools["tmp"] / f"cli_badrec_{d.name}"
        r = run([str(tools["cli"]), "file", "convert", str(d), "--out", str(out), "--fresh", "--workers", "1"])
        assert r.returncode == 3, r.stderr[-1500:]
        assert f"partial read, {read} of 60 scans (warn.agilent.damaged)" in r.stderr, r.stderr[-1500:]
        cli = next(out.glob("*.mzML")).read_bytes()
        assert cli.count(b"<spectrum ") == read
        wasm = da_wasm(tools, "agilent", d)
        assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_a_dropped_agilent_qtof_record_keeps_the_calibration_of_the_later_scans_on_both_faces(tools):
    """A Q-TOF `.D` of 8 profile scans with a mass calibration row per scan, whose 3rd index record has no time: the CLI and the module give the same mzML, and every kept
    scan has the m/z it has in the whole run (its row of `MSMassCal.bin` is taken by its place in `MSScan.bin`, not by its place among the kept records)."""
    import agilent_sintetico
    whole = agilent_sintetico.write_lcms(tools["tmp"] / "in_qtof_whole", "cal.D", "profile", 8)
    cal = bytearray(72)
    for k in range(8):                                    # a different A per scan: a shifted row shows in every m/z
        cal += struct.pack("<I", 10) + struct.pack("<10d", 0.1 + 0.001 * k, 0.0, 0.0, 1e9, 0, 0, 0, 0, 0, 0)
    (whole / "AcqData" / "MSMassCal.bin").write_bytes(bytes(cal))
    hurt = tools["tmp"] / "in_qtof_hurt"
    shutil.copytree(whole.parent, hurt)
    f = hurt / "cal.D" / "AcqData" / "MSScan.bin"
    b = bytearray(f.read_bytes())
    at = 160 + 2 * agilent_sintetico.LREC.size + 12       # ScanTime of the 3rd record
    b[at:at + 8] = struct.pack("<d", float("nan"))
    f.write_bytes(bytes(b))
    out = {}
    for tag, d, read in (("whole", whole, 8), ("hurt", hurt / "cal.D", 7)):
        o = tools["tmp"] / f"cli_qtof_{tag}"
        r = run([str(tools["cli"]), "file", "convert", str(d), "--out", str(o), "--fresh", "--workers", "1"])
        assert r.returncode == (0 if tag == "whole" else 3), r.stderr[-1500:]
        cli = next(o.glob("*.mzML")).read_bytes()
        assert cli.count(b"<spectrum ") == read
        assert sha(da_wasm(tools, "agilent", d)) == sha(cli)
        out[tag] = cli
    first = lambda x: {m.group(1): m.group(2) for m in re.finditer(rb'id="scan=(\d+)".*?<binary>([^<]*)</binary>', x, re.S)}
    a, h = first(out["whole"]), first(out["hurt"])
    assert set(h) == set(a) - {b"3"}
    assert all(h[k] == a[k] for k in h)


def test_a_gc_run_with_data_ms_on_top_and_only_contents_in_acqdata_reads_on_both_faces(tools):
    """The shape of a GC/MS .D copied without its converted index (data.ms at the top, AcqData with only Contents.xml, side files beside it): the CLI and the module give the same mzML,
    the same scans as the older run with the data.ms alone, and the run is read as GC (EI) from Contents.xml."""
    import agilent_sintetico
    d = agilent_sintetico.write_old(tools["tmp"] / "in_agilent_gc", "gcsynth.D", 60, gc=True)
    cli = da_cli(tools, "agilent_gc", d)      # its own output folder: the other Agilent tests leave theirs in the shared tmp
    assert cli.count(b"<spectrum ") == 60
    wasm = da_wasm(tools, "agilent", d)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
    bare = da_cli(tools, "agilent_gcbare", agilent_sintetico.write_old(tools["tmp"] / "in_agilent_gc_bare", "gcsynth.D", 60))
    assert bare.count(b"<spectrum ") == 60


def test_wiff_with_dad_and_method_equals_cli_with_dad(tools):
    """A 3200 QTRAP variant (version-1 blocks) with an optical detector and an LC method: the module writes the matrix (`MS:1000804` spectra) and the method
    (`mzLab method/1`), byte for byte what `mzlab-cli file convert --set conv.dad=true` writes."""
    d = tools["tmp"] / "in_dadmetodo"
    r = run([sys.executable, str(ROOT / "tools/wiff_riferimento.py"), str(d)])
    assert r.returncode == 0, r.stderr[-1500:]
    ds = d / "dadmetodo.wiff"
    cli = da_cli(tools, "sciex_dad", ds, "--set", "conv.dad=true")
    wasm = da_wasm(tools, "sciex", ds)
    assert b"MS:1000804" in cli and b"mzLab method/1" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))



def test_wiff_with_device_traces_equals_cli(tools):
    """A 3200 QTRAP variant with device traces (two pressures, a flow, a temperature: tools/wiff_dispositivi.py): the module writes them as chromatograms,
    the pressures in pascal as a `pressure array`, byte for byte what `mzlab-cli file convert` writes."""
    d = tools["tmp"] / "in_dispositivi"
    r = run([sys.executable, str(ROOT / "tools/wiff_riferimento.py"), str(d)])
    assert r.returncode == 0, r.stderr[-1500:]
    ds = d / "dispositivi.wiff"
    cli = da_cli(tools, "sciex_dev", ds)
    wasm = da_wasm(tools, "sciex", ds)
    assert cli.count(b'name="pressure array"') == 2 and b"Oven Temperature" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))

def test_wiff_with_sparse_product_scans_equals_cli(tools):
    """A 3200 QTRAP product-ion sample of sparse scans (tools/wiff_prodotto_rado.py: 0 to 5 points, padded streams, an index value at +26 that is not
    the point count): the module writes every scan, byte for byte what `mzlab-cli file convert` writes."""
    d = tools["tmp"] / "in_rado"
    r = run([sys.executable, str(ROOT / "tools/wiff_prodotto_rado.py"), str(d)])
    assert r.returncode == 0, r.stderr[-1500:]
    ds = d / "rado.wiff"
    cli = da_cli(tools, "sciex_rado", ds)
    wasm = da_wasm(tools, "sciex", ds)
    assert cli.count(b"<spectrum ") == len(json.loads((d / "rado.json").read_text())["spectra"])
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_wiff_with_odd_scan_blocks_equals_cli(tools):
    """Sparse product-ion scans with a few blocks their bytes contradict (tools/wiff_prodotto_rado.py --odd): the CLI writes the sample with the other
    scans and code 3 (warn.wiff.damaged), never a refusal, and the module writes the same bytes."""
    d = tools["tmp"] / "in_storto"
    r = run([sys.executable, str(ROOT / "tools/wiff_prodotto_rado.py"), str(d), "--odd"])
    assert r.returncode == 0, r.stderr[-1500:]
    ds = d / "storto.wiff"
    cli = da_cli(tools, "sciex_storto", ds, code=3)
    wasm = da_wasm(tools, "sciex", ds)
    assert cli.count(b"<spectrum ") == len(json.loads((d / "storto.json").read_text())["spectra"])
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def first_diff(a: bytes, b: bytes):
    for i, (x, y) in enumerate(zip(a, b)):
        if x != y:
            return i, a[max(0, i - 60):i + 60], b[max(0, i - 60):i + 60]
    return None
