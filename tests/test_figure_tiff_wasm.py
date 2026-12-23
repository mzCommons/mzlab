"""One raw RGBA8 preview, two transports, one TIFF. Parse the IFD independently."""
import json
import random
import struct
import subprocess

import pytest

from cargo_util import cli_argv, run, wasm_leg, wasm_module

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def module(tmp_path_factory):
    folder = tmp_path_factory.mktemp("figure_tiff")
    wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-figure-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(folder), str(wasm))
    return str(folder / "mzlab_figure_wasm.js")


NODE = """
const [pkg, src, dest, w, h, dpi, mode] = process.argv.slice(1);
const fs = require('fs'), {figure_tiff} = require(pkg);
const view = fs.readFileSync(src);
const storage = new Uint8Array(view.length + 8);
storage.set(view, 4);
const rgba = mode === 'wrong' ? new Uint16Array(view.length) : storage.subarray(4, 4 + view.length);
let bytes = 0, calls = 0;
const parts = [];
try {
    const total = figure_tiff(rgba, Number(w), Number(h), Number(dpi), (offset, data) => {
        if (offset !== bytes || !(data instanceof Uint8Array) || !data.length || data.length > 65536)
            throw Error('bad chunk');
        if (++calls === 2 && mode === 'fail') throw Error('sink failed');
        parts.push(data);
        bytes += data.length;
    });
    if (total !== bytes) throw Error('bad length');
    fs.writeFileSync(dest, Buffer.concat(parts));
    process.stdout.write(JSON.stringify({bytes, calls}));
} catch (error) {
    process.stdout.write(JSON.stringify({...JSON.parse(String(error)), calls}));
}
"""


def render(module, tmp_path, pixels, w, h, dpi, mode="normal"):
    src, native, wasm = (tmp_path / name for name in ("plot.rgba", "native.tiff", "wasm.tiff"))
    src.write_bytes(pixels)
    cmd = cli_argv("file", "figure", str(src), "--format", "tiff", "--out", str(native),
                   "--width", str(w), "--height", str(h), "--dpi", str(dpi), "--json")
    cli = subprocess.run(cmd, capture_output=True, text=True)
    js = run("node", "-e", NODE, module, str(src), str(wasm), str(w), str(h), str(dpi), mode)
    return cli, json.loads(js.stdout), native, wasm


def unlzw(data):
    """TIFF 6.0 LZW, written apart from the Rust encoder: MSB first, the width grows one code early."""
    out, table, width, bits, held, last = [], [], 9, 0, 0, None
    for byte in data:
        bits, held = (bits << 8 | byte) & 0xffffff, held + 8
        if held < width:
            continue
        held -= width
        code = bits >> held & (1 << width) - 1
        if code == 257:
            return b"".join(out)
        if code == 256:
            table, width, last = [bytes([i]) for i in range(256)] + [b"", b""], 9, None
            continue
        entry = table[code] if code < len(table) else last + last[:1]
        if last is not None:
            table.append(last + entry[:1])
        out.append(entry)
        last = entry
        width = 9 + sum(len(table) >= n for n in (511, 1023, 2047))
    raise AssertionError("LZW strip without an end code")


def verify_ifd(data, pixels, width, height, dpi):
    assert struct.unpack_from("<2sHI", data) == (b"II", 42, 8)
    count, = struct.unpack_from("<H", data, 8)
    entries = {}
    for i in range(count):
        tag, kind, n, value = struct.unpack_from("<HHII", data, 10 + i * 12)
        assert tag not in entries
        entries[tag] = kind, n, value
    assert struct.unpack_from("<I", data, 10 + 12 * count) == (0,)
    assert entries[256] == (4, 1, width) and entries[257] == (4, 1, height)
    # Journals refuse an alpha channel: opaque pixels are plain RGB.
    opaque = all(a == 255 for a in pixels[3::4])
    channels = 3 if opaque else 4
    assert (338 in entries) == (not opaque)
    assert entries[258][:2] == (3, channels)
    assert struct.unpack_from(f"<{channels}H", data, entries[258][2]) == (8,) * channels
    kind, n, compression = entries[259]
    assert (kind, n) == (3, 1) and compression in (1, 5)
    for tag, value in [(262, 2), (277, channels), (284, 1), (296, 2)] + [(338, 2)] * (not opaque):
        assert entries[tag] == (3, 1, value)
    for tag in [282, 283]:
        assert entries[tag][:2] == (5, 1)
        assert struct.unpack_from("<II", data, entries[tag][2]) == (dpi, 1)

    def longs(tag):
        kind, n, value = entries[tag]
        assert kind == 4 and 1 <= n <= 4096
        return (value,) if n == 1 else struct.unpack_from(f"<{n}I", data, value)

    offsets, lengths = longs(273), longs(279)
    rows = entries[278][2]
    assert 0 < rows <= 64
    assert len(offsets) == len(lengths) == (height + rows - 1) // rows
    assert offsets[-1] + lengths[-1] == len(data)
    strips = [data[start:start + size] for start, size in zip(offsets, lengths)]
    plain = width * height * channels
    # LZW only where it saves space.
    assert sum(lengths) == plain if compression == 1 else sum(lengths) < plain
    if compression == 5:
        strips = [unlzw(strip) for strip in strips]
    for i, strip in enumerate(strips):
        assert len(strip) == min(rows, height - i * rows) * width * channels <= 256 * 1024
    assert b"".join(strips) == (bytes(v for i, v in enumerate(pixels) if i % 4 != 3) if opaque else pixels)
    return compression


@pytest.mark.parametrize("w,h,dpi,alpha", [(1, 1, 1, (0,)), (2, 1, 300, (0, 127)), (720, 360, 300, (0, 127, 255)), (65536, 1, 65536, (0, 127, 255)),
                                           (1, 1, 1, (255,)), (721, 361, 300, (255,)), (65536, 1, 65536, (255,))])
def test_same_pixels_and_bytes(module, tmp_path, w, h, dpi, alpha):
    pixels = bytes((i * 13 + 19) % 256 if i % 4 != 3 else alpha[(i // 4) % len(alpha)]
                   for i in range(w * h * 4))
    cli, js, native, wasm = render(module, tmp_path, pixels, w, h, dpi)
    assert cli.returncode == 0, (cli.stdout, cli.stderr)
    data = native.read_bytes()
    assert js["bytes"] == len(data) and data == wasm.read_bytes()
    assert json.loads(cli.stdout) == {"schema": "figure-export/1", "format": "tiff", "width": w,
                                      "height": h, "dpi": dpi, "bytes": len(data)}
    verify_ifd(data, pixels, w, h, dpi)


@pytest.mark.parametrize("alpha", [0, 255])
def test_a_figure_is_lzw(module, tmp_path, alpha):
    """A white page with a dark line: more than one strip, codes of every width."""
    w, h = 700, 150
    pixels = bytearray(bytes([255, 255, 255, alpha]) * (w * h))
    for y in range(h):
        for x in range(0, w, 1 + y % 7):
            if (x * x + y * 31) % 11 == 0:
                pixels[(y * w + x) * 4:(y * w + x) * 4 + 4] = bytes([x % 256, y, 90, 255])
    cli, js, native, wasm = render(module, tmp_path, bytes(pixels), w, h, 300)
    assert cli.returncode == 0, (cli.stdout, cli.stderr)
    data = native.read_bytes()
    assert js["bytes"] == len(data) and data == wasm.read_bytes()
    assert verify_ifd(data, bytes(pixels), w, h, 300) == 5


@pytest.mark.parametrize("w,h,dpi,size,reason", [
    (0, 1, 72, 0, "dimensions"), (1, 0, 72, 0, "dimensions"),
    (1, 1, 0, 4, "resolution"), (4096, 4097, 300, 0, "dimensions"),
    (4294967295, 2, 1, 0, "dimensions"), (65537, 1, 72, 0, "strip_limit"),
    (1, 262145, 1, 0, "strip_limit"), (1, 1, 1, 3, "pixel_length"), (1, 1, 1, 5, "pixel_length"),
])
def test_same_refusal_before_output(module, tmp_path, w, h, dpi, size, reason):
    cli, js, native, wasm = render(module, tmp_path, bytes(size), w, h, dpi)
    assert cli.returncode == 1 and not native.exists() and not wasm.exists()
    doc = json.loads(cli.stdout)
    assert js["calls"] == 0
    assert doc["error_key"] == js["error_key"] == "err.export.invalid"
    assert doc["params"]["reason"] == js["params"]["reason"] == reason


@pytest.mark.parametrize("w,mode", [(1, "wrong"), (1.25, "normal"), (4294967297, "normal")])
def test_no_implicit_wasm_truncation_or_wider_channels(module, tmp_path, w, mode):
    _, js, _, wasm = render(module, tmp_path, bytes(4), w, 1, 72, mode)
    assert js["calls"] == 0 and js["error_key"] == "err.export.invalid"
    assert not wasm.exists()


def test_failed_sink_is_not_retried(module, tmp_path):
    # Noise does not compress: the file needs more than one chunk.
    noise = random.Random(1).randbytes(512 * 100 * 4)
    cli, js, native, wasm = render(module, tmp_path, noise, 512, 100, 72, "fail")
    assert cli.returncode == 0 and native.exists() and not wasm.exists()
    assert js["error_key"] == "error.io" and js["calls"] == 2
