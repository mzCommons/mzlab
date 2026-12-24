"""Compare frozen vector exports from the CLI and web binding with the PNG preview."""
import argparse
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
MODULE = "mzlab_figure_wasm"
ENCODE = """async ([format, body]) => {
    const mod = await import('/mzlab_figure_wasm.js');
    const {memory} = await mod.default();
    const before = memory.buffer.byteLength;
    const bytes = [];
    const size = mod['figure_' + format](body, (offset, chunk) => {
        if (offset !== bytes.length || !chunk.length || chunk.length > 65536)
            throw Error('Invalid vector chunk');
        bytes.push(...chunk);
    });
    if (!size || size !== bytes.length) throw Error('Incomplete vector output');
    return {bytes, before, after:memory.buffer.byteLength};
}"""


def request(label, paths, width, height, dpi, blue):
    items = [{"Polyline": {"points": points, "color": color, "width": 2}}
             for points, color in zip(paths, ([0, 0, 0], list(bytes.fromhex(blue[1:]))), strict=True)]
    items.append({"Label": {"at": [40, 30], "size": 18, "text": label, "color": [0, 0, 0]}})
    return {"dpi": dpi, "scene": {"width": width, "height": height, "background": None, "primitives": items}}


def native(cli, fmt, body):
    with TemporaryDirectory() as tmp:
        src, dst = Path(tmp) / "scene.json", Path(tmp) / ("out." + fmt)
        src.write_text(body, encoding="utf-8")
        result = subprocess.check_output([cli, "file", "figure", src, "--format", fmt, "--out", dst, "--json"])
        data = dst.read_bytes()
        spec = json.loads(body)
        assert json.loads(result) == {"format": fmt, "schema": "figure-export/1", "bytes": len(data),
                                      "dpi": spec["dpi"], **{k: spec["scene"][k] for k in ("width", "height")}}
        return data


def refusal(page, cli, fmt, body, reason):
    expected = {"error_key": "err.export.invalid", "params": {"reason": reason}}
    with TemporaryDirectory() as tmp:
        src, dst = Path(tmp) / "bad.json", Path(tmp) / ("out." + fmt)
        src.write_text(body, encoding="utf-8")
        dst.write_bytes(b"previous")
        result = subprocess.run([cli, "file", "figure", src, "--format", fmt, "--out", dst, "--json"],
                                capture_output=True, check=False)
        assert result.returncode == 1 and dst.read_bytes() == b"previous"
        error = json.loads(result.stdout)
        assert error["schema"] == "error/1" and all(error[k] == v for k, v in expected.items())
    error = page.evaluate("""async ([format, body]) => {
        const mod = await import('/mzlab_figure_wasm.js');
        let writes = 0;
        try { mod['figure_' + format](body, () => writes++); }
        catch (e) { if (!writes) return JSON.parse(String(e)); }
        throw Error('Invalid input produced output');
    }""", [fmt, body])
    assert error == expected


def check_svg(data, spec):
    scene = spec["scene"]
    root = ET.fromstring(data)
    assert root.tag == "{http://www.w3.org/2000/svg}svg"
    assert root.attrib["viewBox"] == f"0 0 {scene['width']} {scene['height']}"
    assert [child.tag.split("}")[-1] for child in root] == ["metadata", "polyline", "polyline", "text"]
    for line, item in zip(root.findall("{*}polyline"), scene["primitives"][:2], strict=True):
        coords = [[float(v) for v in xy.split(",")] for xy in line.attrib["points"].split()]
        assert coords == [list(xy) for xy in item["Polyline"]["points"]]
    text = root.find("{*}text")
    assert not len(text) and text.text == scene["primitives"][-1]["Label"]["text"]
    assert (float(text.attrib["x"]), float(text.attrib["y"])) == (40, 30)


def check_pdf(data, spec):
    scene = spec["scene"]
    w, h = (scene[k] * 72 / spec["dpi"] for k in ("width", "height"))
    assert f"/MediaBox [0 0 {w:.6f} {h:.6f}]".encode() in data
    assert b"/Subtype /Image" not in data and b"/CreationDate" not in data
    ops = re.findall(rb"^([0-9.]+) ([0-9.]+) ([ml])$", data, re.M)
    expected = [(x, y, b"l" if i else b"m") for item in scene["primitives"][:2]
                for i, (x, y) in enumerate(item["Polyline"]["points"])]
    assert [(float(x), float(y), op) for x, y, op in ops] == expected
    assert subprocess.check_output(["pdftotext", "-", "-"], input=data).decode().strip() == scene["primitives"][-1]["Label"]["text"]


def encode(page, fmt, body, measure=None, requests=None):
    # Include binding load, WASM startup and transfer of the result, but exclude
    # rasterisation of the vector output and all subsequent rejection checks.
    if measure:
        assert not requests, requests
        baseline = measure()
    web = page.evaluate(ENCODE, [fmt, body])
    if not measure:
        return web, {}
    peak = measure()
    assert sorted(requests) == [MODULE + ".js", MODULE + "_bg.wasm"], requests
    return web, {"renderer_hwm_kib": [baseline, peak]}


def compare(page, cli, fmt, spec, png, measure=None, requests=None):
    from PIL import Image
    from figure_formats_probe import bounds

    body = json.dumps(spec)
    data = native(cli, fmt, body)
    assert data == native(cli, fmt, body)
    web, stats = encode(page, fmt, body, measure, requests)
    assert data == bytes(web.pop("bytes"))
    if fmt == "pdf":
        check_pdf(data, spec)
        raw = subprocess.check_output(["pdftoppm", "-singlefile", "-r", str(spec["dpi"]), "-"], input=data)
    else:
        check_svg(data, spec)
        raw = page.evaluate("""async bytes => {
            const bitmap = new Image();
            bitmap.src = URL.createObjectURL(new Blob([new Uint8Array(bytes)], {type:'image/svg+xml'}));
            await bitmap.decode();
            const canvas = document.createElement('canvas');
            canvas.width = bitmap.width; canvas.height = bitmap.height;
            canvas.getContext('2d').drawImage(bitmap, 0, 0);
            URL.revokeObjectURL(bitmap.src);
            return canvas.toDataURL().split(',')[1];
        }""", list(data))
        raw = base64.b64decode(raw)
    with Image.open(io.BytesIO(raw)) as rendered:
        assert rendered.size == png.size
        trace = bounds(rendered.convert("RGBA"))
    ref = bounds(png)
    assert ref and ref[3] > 290 and trace and max(abs(a - b) for a, b in zip(trace, ref)) <= 1
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), bounds=trace, wasm_memory_bytes=web, **stats)


def batches(scenes, renderer_peak):
    formats = ("svg", "pdf")
    if not renderer_peak:
        yield None, scenes.items(), formats
        return
    # A renderer high-water mark cannot be reset between scenes or encoders.
    for size in ((1440, 900), (820, 1180)):
        for item in scenes.items():
            for fmt in formats:
                yield size, [item], [fmt]


def run(browser, args, assets, hashes, size, scenes, formats):
    from figure_formats_probe import AXES, BLUE, W, H, DPI, preview

    requests, measure, metadata = [], None, {}
    page = browser.new_page(service_workers="block", viewport=dict(zip(("width", "height"), size)) if size else None,
                            has_touch=bool(size and size[0] == 820))
    if size:
        from figure_tiff_browser_probe import renderer_peak

        def observe(request):
            name = urlsplit(request.url).path.rsplit("/", 1)[-1]
            if name.startswith(MODULE):
                requests.append(name)

        page.on("request", observe)
        def measure():
            return renderer_peak(browser)

        metadata = dict(viewport=size, module_bytes=assets[MODULE + "_bg.wasm"].stat().st_size)
    page.route("**/*", lambda route: route.abort())
    page.route("http://localhost/", lambda route: route.fulfill(content_type="text/html", body="<html></html>"))
    for name in assets:
        page.route("http://localhost/" + name, lambda route:
                   route.fulfill(path=assets[route.request.url.split("/")[-1]]))
    page.goto("http://localhost/")
    for label, points in scenes:
        png = preview(page, label, points)
        spec = request(label, [AXES, points], W, H, DPI, BLUE)
        result = {fmt: compare(page, args.cli, fmt, spec, png, measure, requests) for fmt in formats}
        print(json.dumps(dict(label=label, binaries=hashes, **metadata, **result)))
    for fmt in formats:
        refusal(page, args.cli, fmt, "{}", "invalid_scene")
    if "pdf" in formats:
        unsupported = request("Δ", [AXES, AXES], W, H, DPI, BLUE)
        refusal(page, args.cli, "pdf", json.dumps(unsupported), "unsupported_text")


def main():
    if not __debug__:
        raise SystemExit("Run without -O to keep validation enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=ROOT / "target/release/mzlab-cli")
    parser.add_argument("--figure", type=Path, default=ROOT / "site/static/wasm-feat/figure")
    parser.add_argument("--renderer-peak", action="store_true",
                        help="measure Linux Chromium renderer VmHWM per fixture, format and viewport")
    args = parser.parse_args()
    args.cli = args.cli.resolve()
    from playwright.sync_api import sync_playwright
    from figure_formats_probe import SCENES, WEB

    assets = {name: WEB / name for name in ("figure-preview.js", "figure-scene.js", "png-meta.js")}
    for name in (MODULE + ".js", MODULE + "_bg.wasm"):
        assets[name] = args.figure / name
    hashes = {path.name: hashlib.sha256(path.read_bytes()).hexdigest()
              for path in (args.cli, assets[MODULE + "_bg.wasm"])}
    with sync_playwright() as pw:
        for size, scenes, formats in batches(SCENES, args.renderer_peak):
            browser = pw.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM"))
            try:
                run(browser, args, assets, hashes, size, scenes, formats)
            finally:
                browser.close()


if __name__ == "__main__":
    main()
