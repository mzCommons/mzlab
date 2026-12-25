"""The page of the app in one file (crates/mzlab-desktop/web_file.py): every file of dist/ comes back, the example files too, whose arrays are packed as numbers.
Also writes the data of the Rust tests (`python3 tests/test_app_web_file.py`): `web.pack` of the small page in tests/data/web, and `zlib_six.bin`, streams of zlib."""
import base64
import importlib.util
import json
import pathlib
import random
import re
import shutil
import struct
import subprocess
import sys
import zlib

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
DESK = ROOT / "crates/mzlab-desktop"
DATA = DESK / "tests/data"
spec = importlib.util.spec_from_file_location("web_file", DESK / "web_file.py")
web_file = importlib.util.module_from_spec(spec)
spec.loader.exec_module(web_file)
needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
# zlib-ng (Python 3.14 on Windows) compresses to other bytes: there web_file.py keeps an mzML as it is, and only the numbers can be compared.
# The programs we publish are built with Python 3.13
CLASSIC = not hasattr(zlib, "ZLIBNG_VERSION")
UNPACK = "const c=[];process.stdin.on('data',b=>c.push(b)).on('end',()=>process.stdout.write(require('zlib').brotliDecompressSync(Buffer.concat(c))))"


def restored(b: bytes, form: int) -> bytes:
    """What src/web_file.rs does with the unpacked form 2 or 3 of an mzML."""
    n = struct.unpack_from("<I", b)[0]
    sizes, at, arrays = struct.unpack_from(f"<{n}I", b, 4), 4 * n + 4, []
    for size in sizes:
        a = b[at:at + size]
        at += size
        if form == 3 and size % 8 == 0:
            k, v, out = size // 8, 0, bytearray()
            for i in range(k):
                v = (v + int.from_bytes(a[i::k], "little")) % (1 << 64)
                out += v.to_bytes(8, "little")
            a = bytes(out)
        arrays.append(base64.b64encode(zlib.compress(a)) if a else b"")
    parts = b[at:].split(b"<binary></binary>")
    assert len(parts) == n + 1
    return parts[0] + b"".join(b"<binary>" + a + b"</binary>" + p for a, p in zip(arrays, parts[1:], strict=True))


def numbers(b: bytes) -> bytes:
    """An mzML with its arrays unpacked, the same whatever zlib wrote them."""
    return re.sub(rb"<binary>([^<]+)</binary>", lambda m: b"<binary>" + zlib.decompress(base64.b64decode(m[1])).hex().encode() + b"</binary>", b)


def read(raw: bytes) -> dict[str, tuple[bytes, int]]:
    n = len(web_file.MAGIC)
    assert raw[:n] == web_file.MAGIC
    body = n + 8 + int.from_bytes(raw[n:n + 8], "little")
    out, end = {}, 0
    for path, at, stored, size, form in json.loads(raw[n + 8:body]):
        assert at == end and stored <= size
        end = at + stored
        part = raw[body + at:body + end]
        if form:
            part = subprocess.run(["node", "-e", UNPACK], input=part, stdout=subprocess.PIPE, check=True).stdout
        if form > 1:
            part = restored(part, form)
        assert len(part) == size or (form > 1 and not CLASSIC)
        out[path] = part, form
    assert body + end == len(raw)
    return out


def bodies() -> list[bytes]:
    """The data of zlib_six.bin: nothing, one byte, ten, noise (stored blocks), text, a long run, numbers, small counts over two windows, far matches."""
    r = random.Random(7)
    far = bytes(r.choice(b"acgt") for _ in range(32000))
    return [b"", b"a", b"abcabcabcd", r.randbytes(20000), b"".join(r.choice([b"mass ", b"peak ", b"scan "]) for _ in range(9000)), bytes(80000),
            struct.pack("<2000d", *(round(50 + i * 0.05 + r.random() / 9, 2) for i in range(2000))),
            bytes(min(9, int(r.expovariate(0.9))) for _ in range(120000)), far + bytes(500) + far + far[:9000]]


def streams() -> bytes:
    """What zlib writes at level 6 for each of them."""
    return b"".join(struct.pack("<I", len(z)) + z for z in map(zlib.compress, bodies()))


@needs_node
def test_every_file_comes_back(tmp_path):
    files = {"/" + f.relative_to(DATA / "web").as_posix(): f.read_bytes() for f in (DATA / "web").rglob("*") if f.is_file()}
    web_file.build(DATA / "web", tmp_path / web_file.NAME)
    got = read((tmp_path / web_file.NAME).read_bytes())
    assert {n: b for n, (b, _) in got.items()} == files and list(got) == sorted(files)
    # one of each form, and the file that the Rust test reads holds the same page
    kept = read((DATA / web_file.NAME).read_bytes())
    assert {n: f for n, (_, f) in kept.items()} == {"/index.html": 1, "/static/dot.png": 0, "/static/empty.txt": 0, "/static/steps.mzML": 3, "/static/words.mzML": 2}
    assert {n: numbers(b) for n, (b, _) in kept.items()} == {n: numbers(b) for n, b in files.items()}
    assert kept == got or not CLASSIC


def test_the_example_files_are_packed_as_numbers():
    whole = {}
    for f in sorted((ROOT / "mzlab/web/esempi").glob("*.mzML")):
        raw = f.read_bytes()
        got = web_file.unpacked(raw)
        kept = 0 if got is None else 1 - len(re.findall(rb"<binary>[^<]", got[0])) / len(re.findall(rb"<binary>[^<]", raw))
        whole[f.name] = kept > 0.99
        if got and f.stat().st_size < 1_000_000:
            assert restored(got[0], 2) == raw and restored(got[1], 3) == raw
    # the arrays of this one were written by another library
    assert not whole["GC-EI.mzML"] and (all(ok for n, ok in whole.items() if n != "GC-EI.mzML") or not CLASSIC)


def test_the_streams_of_the_rust_test_are_those_of_zlib():
    raw, at, got = (DATA / "zlib_six.bin").read_bytes(), 0, []
    while at < len(raw):
        n = struct.unpack_from("<I", raw, at)[0]
        got.append(zlib.decompress(raw[at + 4:at + 4 + n]))
        at += 4 + n
    assert got == bodies()
    assert raw == streams() or not CLASSIC


def test_no_page_is_left_to_tauri():
    conf, mac = (json.loads((DESK / n).read_text(encoding="utf-8")) for n in ("tauri.conf.json", "tauri.macos.conf.json"))
    assert conf["build"]["frontendDist"] is None and mac["bundle"]["resources"] == {web_file.NAME: web_file.NAME}
    assert "resources" not in conf["bundle"]
    rust = (DESK / "src/web_file.rs").read_text(encoding="utf-8")
    assert f'NAME: &str = "{web_file.NAME}"' in rust and 'b"mzweb/2\\n"' in rust


def test_no_node_program_stops_the_build(tmp_path, monkeypatch):
    monkeypatch.setattr(web_file.shutil, "which", lambda _: None)
    with pytest.raises(SystemExit, match="node"):
        web_file.build(tmp_path, tmp_path / "x")


def small_page() -> None:
    """tests/data/web: invented numbers only."""
    def binary(raw: bytes, level: int = 6) -> bytes:
        return b"<binary>" + (base64.b64encode(zlib.compress(raw, level)) if raw else b"") + b"</binary>\n"
    r, web = random.Random(3), DATA / "web"
    (web / "static").mkdir(parents=True, exist_ok=True)
    steps = b"".join(binary(struct.pack("<400d", *(i * 0.25 + k for i in range(400)))) for k in range(3))
    pool = [r.randbytes(24) for _ in range(6)]
    words = b"".join(binary(b"".join(r.choice(pool) for _ in range(60))) for _ in range(3)) + binary(b"") + binary(bytes(range(200)) * 4, 9) + binary(b"odd")
    for n, b in {"index.html": b"<!doctype html>\n" * 50, "static/dot.png": r.randbytes(200), "static/empty.txt": b"",
                 "static/steps.mzML": b"<mzML>\n" + steps + b"</mzML>\n", "static/words.mzML": b"<mzML>\n" + words + b"</mzML>\n"}.items():
        (web / n).write_bytes(b)


if __name__ == "__main__":
    small_page()
    web_file.build(DATA / "web", DATA / web_file.NAME)
    (DATA / "zlib_six.bin").write_bytes(streams())
    sys.exit(0)
