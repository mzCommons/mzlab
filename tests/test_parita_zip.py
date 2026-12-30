"""file unzip answers the same on the site's .wasm (mzlab-pack-wasm, through Node) and in the app (mzlab-cli): the same unzip-run/1 document and the same files byte for byte,
on synthetic archives made with Python's zipfile: stored, deflate, Deflate64 and XZ entries, a .d folder kept together, loose files, a zip with only text, a zip bomb, a bad CRC, an unsafe name.
Skipped without cargo, wasm-bindgen or node."""
import json
import lzma
import subprocess
import zipfile
import zlib
from pathlib import Path

import pytest
from cargo_util import build, cli_argv, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def data(n, seed):
    return bytes(((i * 2654435761 + seed) >> 11) & 255 for i in range(n))


MZML = b"<?xml version='1.0'?><indexedmzML><mzML>" + b"<spectrum/>" * 4000 + b"</mzML></indexedmzML>"


def make(path, entries, method=zipfile.ZIP_DEFLATED):
    with zipfile.ZipFile(path, "w", method) as z:
        for name, b in entries:
            z.writestr(zipfile.ZipInfo(name, (2020, 1, 1, 0, 0, 0)), b, compress_type=method)
    return path


def cli(*a, code=0):
    r = subprocess.run(cli_argv(*a), cwd=ROOT, capture_output=True)
    assert r.returncode == code, (a, r.returncode, r.stderr[-2000:])
    return r.stdout.decode(), r.stderr.decode()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    out = tmp_path_factory.mktemp("pkg")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-pack-wasm")
    subprocess.run(["wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(out), str(ROOT / "target/wasm32-unknown-unknown/release/mzlab_pack_wasm.wasm")], check=True, capture_output=True)
    build("-p", "mzlab-cli")
    return out


def wasm(pkg, tmp, **job):
    jf = tmp / f"job-{len(list(tmp.glob('job-*')))}.json"
    jf.write_text(json.dumps(job))
    r = subprocess.run(["node", str(ROOT / "tests/zip_wasm_node.js"), str(pkg), str(jf)], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    return json.loads(r.stdout)


def tree(d):
    return {p.relative_to(d).as_posix(): p.read_bytes() for p in sorted(d.rglob("*")) if p.is_file()}


CAMPAIGN = [("run/a.mzML", MZML), ("run/S1.d/AcqData/MSScan.bin", data(9000, 1)), ("run/S1.d/sample.xml", data(700, 3)), ("run/notes.txt", b"hello"), ("__MACOSX/run/._a.mzML", b"fork")]


@pytest.mark.parametrize("method", [zipfile.ZIP_DEFLATED, zipfile.ZIP_STORED])
def test_the_site_and_the_app_write_the_same_files_and_document(pkg, tmp_path, method):
    z = make(tmp_path / "c.zip", CAMPAIGN, method)
    app, site = tmp_path / "app", tmp_path / "site"
    doc_app, _ = cli("file", "unzip", str(z), "--out", str(app), "--json")
    out = wasm(pkg, tmp_path, zip=str(z), out=str(site))
    assert out["doc"] == doc_app
    assert tree(app) == tree(site)
    assert set(tree(app)) == {"run/a.mzML", "run/S1.d/AcqData/MSScan.bin", "run/S1.d/sample.xml"}
    assert tree(app)["run/a.mzML"] == MZML
    d = json.loads(doc_app)
    assert [f["name"] for f in d["files"]] == ["a.mzML", "S1.d/AcqData/MSScan.bin", "S1.d/sample.xml"] and d["ignored"] == 2


def packed_as(tmp_path, method, packed, want):
    """A zip whose first entry has a method Python cannot write (`packed` unpacks to `want`): it is stored and its headers are changed."""
    raw = bytearray(make(tmp_path / "w.zip", [("a.mzML", packed), ("b.mzML", MZML)], zipfile.ZIP_STORED).read_bytes())
    for head, at in ((b"PK\x03\x04", 8), (b"PK\x01\x02", 10)):
        i = raw.index(head) + at
        raw[i:i + 2] = method.to_bytes(2, "little")
        raw[i + 6:i + 10] = zlib.crc32(want).to_bytes(4, "little")
        raw[i + 14:i + 18] = len(want).to_bytes(4, "little")
    z = tmp_path / f"m{method}.zip"
    z.write_bytes(bytes(raw))
    return z


@pytest.mark.parametrize("props", [{"preset": 9}, {"preset": 1, "lc": 0, "lp": 3, "pb": 0}, {"dict_size": 5000, "lc": 4, "pb": 4}])
def test_an_xz_entry_reads_alike(pkg, tmp_path, props):
    # text, noise that is stored in its chunks, and a match that reaches far back
    want = MZML + data(300_000, 5) + b"".join(b"%d %d;" % (i, i * i % 1009) for i in range(200_000)) + MZML
    packed = lzma.compress(want, check=lzma.CHECK_SHA256, filters=[{"id": lzma.FILTER_LZMA2, **props}])
    z = packed_as(tmp_path, 95, packed, want)
    app, site = tmp_path / "app", tmp_path / "site"
    doc_app, _ = cli("file", "unzip", str(z), "--out", str(app), "--json")
    assert wasm(pkg, tmp_path, zip=str(z), out=str(site))["doc"] == doc_app
    assert tree(app) == tree(site) == {"a.mzML": want, "b.mzML": MZML}


def test_a_damaged_xz_entry_is_refused_alike(pkg, tmp_path):
    packed = bytearray(lzma.compress(MZML, check=lzma.CHECK_CRC64))
    packed[60] ^= 4
    refused(pkg, tmp_path, packed_as(tmp_path, 95, packed, MZML), "err.zip.bad", 3)


def test_a_deflate64_entry_reads_alike(pkg, tmp_path):
    # 200,000 equal bytes as another program packs them
    want, packed = b"A" * 200_000, bytes.fromhex("73741cbdff07a3f7ffc071f4fe1f388e2e350000")
    z = packed_as(tmp_path, 9, packed, want)
    app, site = tmp_path / "app", tmp_path / "site"
    doc_app, _ = cli("file", "unzip", str(z), "--out", str(app), "--json")
    assert wasm(pkg, tmp_path, zip=str(z), out=str(site))["doc"] == doc_app
    assert tree(app) == tree(site) == {"a.mzML": want, "b.mzML": MZML}


def test_the_content_of_a_vendor_folder_gets_its_folder_back(pkg, tmp_path):
    z = make(tmp_path / "S1.d.zip", [("AcqData/MSScan.bin", data(900, 1)), ("AcqData/m.m/a.xml", data(70, 3))])
    app, site = tmp_path / "app", tmp_path / "site"
    doc_app, _ = cli("file", "unzip", str(z), "--out", str(app), "--json")
    assert wasm(pkg, tmp_path, zip=str(z), out=str(site))["doc"] == doc_app
    assert tree(app) == tree(site)
    assert set(tree(app)) == {"S1.d/AcqData/MSScan.bin", "S1.d/AcqData/m.m/a.xml"}


def test_the_dry_run_lists_the_same_files_and_writes_nothing(pkg, tmp_path):
    z = make(tmp_path / "c.zip", CAMPAIGN)
    doc_app, _ = cli("file", "unzip", str(z), "--out", str(tmp_path / "none"), "--dry-run", "--json")
    out = wasm(pkg, tmp_path, zip=str(z), out=str(tmp_path / "none2"), dry_run=True)
    assert out["doc"] == doc_app and json.loads(doc_app)["dry_run"] is True
    assert not (tmp_path / "none").exists() and not (tmp_path / "none2").exists()


def refused(pkg, tmp_path, z, key, code, **job):
    r = subprocess.run(cli_argv("file", "unzip", str(z), "--out", str(tmp_path / "app"), "--json", *(["--max-bytes", str(job["max_bytes"])] if "max_bytes" in job else [])), cwd=ROOT, capture_output=True)
    assert r.returncode == code, r.stderr[-1000:]
    assert f"[{key}]" in r.stderr.decode() or key in r.stderr.decode() + r.stdout.decode()
    out = wasm(pkg, tmp_path, zip=str(z), out=str(tmp_path / "site"), **job)
    assert json.loads(out["error"])["error_key"] == key
    assert not (tmp_path / "app").exists() or not tree(tmp_path / "app")
    assert not (tmp_path / "site").exists() or not tree(tmp_path / "site")


def test_a_zip_with_only_text_is_refused_naming_its_first_entries(pkg, tmp_path):
    z = make(tmp_path / "t.zip", [("a.txt", b"x"), ("b.csv", b"y"), ("c.pdf", b"z"), ("d.doc", b"w")])
    refused(pkg, tmp_path, z, "err.zip.noKnown", 1)
    assert json.loads(wasm(pkg, tmp_path, zip=str(z), out=str(tmp_path / "s"))["error"])["params"]["names"] == "a.txt, b.csv, c.pdf"


def test_a_bomb_a_bad_crc_and_an_unsafe_name_are_refused_alike(pkg, tmp_path):
    big = make(tmp_path / "b.zip", [("b.mzML", bytes(120 << 20))])
    refused(pkg, tmp_path, big, "err.zip.tooBig", 1, max_bytes=1 << 20)
    # the directory says 5 MB for what is 120 MB of zeros: stopped as soon as it passes what the header declared
    raw = bytearray(big.read_bytes())
    i = raw.index(b"PK\x01\x02")
    raw[i + 24:i + 28] = (5 << 20).to_bytes(4, "little")
    j = raw.index(b"PK\x03\x04")
    raw[j + 22:j + 26] = (5 << 20).to_bytes(4, "little")
    bomb = tmp_path / "bomb.zip"
    bomb.write_bytes(bytes(raw))
    refused(pkg, tmp_path, bomb, "err.zip.bomb", 3)
    ok = bytearray(make(tmp_path / "k.zip", [("a.mzML", MZML)], zipfile.ZIP_STORED).read_bytes())
    ok[ok.index(b"<mzML>")] ^= 1
    (tmp_path / "crc.zip").write_bytes(bytes(ok))
    refused(pkg, tmp_path, tmp_path / "crc.zip", "err.zip.crc", 3)
    refused(pkg, tmp_path, make(tmp_path / "u.zip", [("../evil.mzML", b"x")]), "err.zip.unsafe", 3)


def test_an_archive_far_denser_than_measurement_files_is_refused_alike(pkg, tmp_path):
    # five files that declare 1.1 GB from 2 MB each: refused from the directory alone, nothing is inflated
    raw = bytearray(make(tmp_path / "d.zip", [(f"r{i}.raw", bytes(2 << 20)) for i in range(5)], zipfile.ZIP_STORED).read_bytes())
    at = raw.index(b"PK\x01\x02")
    while at >= 0:
        raw[at + 10:at + 12] = (8).to_bytes(2, "little")
        raw[at + 24:at + 28] = (1_100_000_000).to_bytes(4, "little")
        at = raw.find(b"PK\x01\x02", at + 4)
    z = tmp_path / "dense.zip"
    z.write_bytes(bytes(raw))
    refused(pkg, tmp_path, z, "err.zip.dense", 3)
    # --max-bytes typed by hand is the only limit
    cli("file", "unzip", str(z), "--out", str(tmp_path / "none"), "--dry-run", "--max-bytes", "6GB")


def test_an_existing_file_stops_the_run_unless_forced(pkg, tmp_path):
    z = make(tmp_path / "c.zip", CAMPAIGN)
    app = tmp_path / "app"
    cli("file", "unzip", str(z), "--out", str(app))
    _, err = cli("file", "unzip", str(z), "--out", str(app), code=6)
    assert "err.pack.exists" in err
    cli("file", "unzip", str(z), "--out", str(app), "--force")
    out = wasm(pkg, tmp_path, zip=str(z), out=str(app))
    assert json.loads(out["error"])["error_key"] == "err.pack.exists"
    assert "doc" in wasm(pkg, tmp_path, zip=str(z), out=str(app), force=True)


def test_an_export_of_unicorn_is_one_file(pkg, tmp_path):
    z = make(tmp_path / "run 7.zip", [("Result.xml", b"<Result/>"), ("Chrom.1.Xml", b"<Chromatogram />"), ("Chrom.1_1_True", data(3000, 5))])
    out, app = wasm(pkg, tmp_path, zip=str(z), out=str(tmp_path / "w")), tmp_path / "a"
    cli("file", "unzip", str(z), "--out", str(app))
    assert out and tree(app) == tree(tmp_path / "w") == {"run 7.Result": z.read_bytes()}
