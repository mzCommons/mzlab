"""Compare the CLI file with the lazy figure module on the same frozen scenes.
The Rust input test checks the shared native adapter against a typed scene.
"""
import io
import json
import posixpath
import subprocess
import xml.etree.ElementTree as ET
import zipfile
from pathlib import PurePosixPath

import pytest

from cargo_util import cli_argv, run, wasm_leg, wasm_module

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """
const [pkg, input, output, format] = process.argv.slice(1);
const fs = require('fs'), mod = require(pkg);
try {
    const chunks = [];
    let size = 0;
    const total = mod['figure_' + format](fs.readFileSync(input, 'utf8'), (offset, data) => {
        if (offset !== size || data.length > 65536) throw Error('bad chunk');
        chunks.push(data);
        size += data.length;
    });
    if (total !== size) throw Error('bad length');
    fs.writeFileSync(output, Buffer.concat(chunks));
} catch (error) {
    process.stdout.write(JSON.stringify(JSON.parse(String(error))));
}
"""


@pytest.fixture(scope="module")
def module(tmp_path_factory):
    folder = tmp_path_factory.mktemp("figure_pdf")
    wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-figure-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(folder), str(wasm))
    return str(folder / "mzlab_figure_wasm.js")


def request(dpi, label, points):
    axes = {"Polyline": {"color": [0, 0, 0], "points": [[40, 50], [40, 290], [685, 290]], "width": 2}}
    line = {"Polyline": {"color": [0, 114, 178], "points": points, "width": 2}}
    text = {"Label": {"at": [40, 30], "text": label, "size": 18, "color": [0, 0, 0]}}
    return {"dpi": dpi, "scene": {"width": 720, "height": 360, "background": None,
                                  "primitives": [axes, line, text]}}


def render(module, tmp_path, doc, fmt="pdf"):
    src, native, wasm = (tmp_path / name for name in ("scene.json", f"native.{fmt}", f"wasm.{fmt}"))
    src.write_text(json.dumps(doc), encoding="utf-8")
    cmd = cli_argv("file", "figure", str(src), "--format", fmt, "--out", str(native), "--json")
    cli = subprocess.run(cmd, capture_output=True, text=True)
    result = run("node", "-e", NODE, module, str(src), str(wasm), fmt)
    return cli, result, native, wasm


@pytest.mark.parametrize("dpi,label,points", [
    (72, "m/z 184.0733", [[40, 290], [183, 290], [183, 85], [183, 290],
                          [470, 290], [470, 315], [470, 290], [660, 290]]),
    (300, "RT 3.125 min", [[40, 290], [130, 308], [240, 290], [315, 70], [380, 290], [660, 290]]),
])
def test_same_bytes(module, tmp_path, dpi, label, points):
    cli, result, native, wasm = render(module, tmp_path, request(dpi, label, points))
    assert cli.returncode == 0, (cli.stdout, cli.stderr)
    assert not result.stdout, result.stdout
    data = native.read_bytes()
    assert data.startswith(b"%PDF-1.4") and data == wasm.read_bytes()
    assert json.loads(cli.stdout) == {"schema": "figure-export/1", "format": "pdf",
                                      "width": 720, "height": 360, "dpi": dpi, "bytes": len(data)}


@pytest.mark.parametrize("dpi", [1, 65535])
def test_svg_pixels_and_escaped_labels(module, tmp_path, dpi):
    label = """µg · Δ𝑚  </text><script>"&'</script>"""
    doc = request(dpi, label, [[40, 290], [380, 70], [470, 315]])
    cli, result, native, wasm = render(module, tmp_path, doc, "svg")
    assert cli.returncode == 0 and not result.stdout, (cli.stdout, cli.stderr, result.stdout)
    data = native.read_bytes()
    assert data == wasm.read_bytes()
    assert json.loads(cli.stdout) == {"schema": "figure-export/1", "format": "svg",
                                      "width": 720, "height": 360, "dpi": dpi, "bytes": len(data)}
    root = ET.fromstring(data)
    ns = "{http://www.w3.org/2000/svg}"
    assert root.tag == ns + "svg"
    assert root.attrib == {"width": "720", "height": "360", "viewBox": "0 0 720 360"}
    assert root.findall(ns + "polyline")[1].get("points") == "40.000,290.000 380.000,70.000 470.000,315.000"
    assert root.findtext(ns + "text") == label
    assert not list(root.iter(ns + "script"))


def test_pptx_is_a_slide_of_shapes(module, tmp_path):
    label = "MS² Δ <A & B>"
    cli, result, native, wasm = render(module, tmp_path, request(96, label, [[40, 290], [380, 70], [470, 315]]), "pptx")
    assert cli.returncode == 0 and not result.stdout, (cli.stdout, cli.stderr, result.stdout)
    data = native.read_bytes()
    assert data == wasm.read_bytes()
    assert json.loads(cli.stdout) == {"schema": "figure-export/1", "format": "pptx",
                                      "width": 720, "height": 360, "dpi": 96, "bytes": len(data)}
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        assert z.testzip() is None
        parts = {n: ET.fromstring(z.read(n)) for n in z.namelist()}
    # every part has a type and every relationship leads to a part
    types = {n.get("PartName") for n in parts["[Content_Types].xml"] if n.get("PartName")}
    assert types == {"/" + n for n in parts if not n.endswith(".rels") and n != "[Content_Types].xml"}
    for name, rels in parts.items():
        if name.endswith(".rels"):
            folder = PurePosixPath("/" + name).parent.parent
            assert {posixpath.normpath(folder / r.get("Target")) for r in rels} <= types
    a = "{http://schemas.openxmlformats.org/drawingml/2006/main}"
    slide = parts["ppt/slides/slide1.xml"]
    assert [n.text for n in slide.iter(a + "t")] == [label]
    assert [len(p) for p in slide.iter(a + "path")] == [3, 3]


@pytest.mark.parametrize("fmt,dpi,label,reason", [
    ("pdf", 0, "m/z", "page_size"), ("pdf", 72, "µg", "unsupported_text"),
    ("svg", 0, "m/z", "page_size"), ("pptx", 0, "m/z", "page_size"), ("svg", 65536, "m/z", "page_size"),
    ("svg", 72, "A\x00B", "invalid_scene"), ("svg", 72, "\ud800A", "invalid_scene"),
    ("svg", 72, "\ud800\u00b5", "invalid_scene"), ("svg", 72, "\udc00", "invalid_scene"),
])
def test_same_error_without_output(module, tmp_path, fmt, dpi, label, reason):
    cli, result, native, wasm = render(module, tmp_path, request(dpi, label, [[0, 1], [2, 3]]), fmt)
    assert cli.returncode == 1, (cli.stdout, cli.stderr)
    assert not native.exists() and not wasm.exists()
    error = json.loads(cli.stdout)
    other = json.loads(result.stdout)
    assert error["error_key"] == other["error_key"] == "err.export.invalid"
    assert error["params"]["reason"] == other["params"]["reason"] == reason


@pytest.mark.parametrize("fmt", ["pdf", "svg", "pptx"])
def test_multi_chunk_and_failed_sink(module, tmp_path, fmt):
    doc = request(96, "RT", [[i % 700, i % 350] for i in range(9000)])
    cli, result, native, wasm = render(module, tmp_path, doc, fmt)
    assert cli.returncode == 0 and not result.stdout
    assert native.stat().st_size > 65536
    assert native.read_bytes() == wasm.read_bytes()
    fail = """
    const render = require(process.argv[1])['figure_' + process.argv[3]];
    let calls = 0;
    try {
        render(require('fs').readFileSync(process.argv[2], 'utf8'), () => {
            if (++calls === 2) throw Error('write failed');
        });
    } catch (error) {
        process.stdout.write(JSON.stringify([calls, JSON.parse(String(error)).error_key]));
    }
    """
    r = run("node", "-e", fail, module, str(tmp_path / "scene.json"), fmt)
    assert json.loads(r.stdout) == [2, "error.io"]
