"""Draw: texts with characters outside ASCII (•NO₂, ³P*, hν, Δ) reach the PNG, the SVG and the copied image with every subscript and superscript on its own letters, the .ket keeps the
drawing as it was, and a text that cannot be drawn is named in the message. Needs only the built site. Run from the repo root: python3 tests_e2e/e2e_draw_text_export.py"""
# covers: mzlab/web/disegno-testo.js, mzlab/web/disegno-indigo.js, mzlab/web/draw.js
import json, re, sys, tempfile
from pathlib import Path
from lib import Run, Steps, export_click, free_port, sync_playwright, wait_for_js

SUP, SUB = {"superscript": True}, {"subscript": True}
# each text with the height of its glyphs: u above, - on the line, d below
CASES = {"dot NO2": ([("•", SUP), ("NO", {}), ("2", SUB)], "u--d"), "dot NO3": ([("•", SUP), ("NO", {}), ("3", SUB)], "u--d"), "dot NO": ([("•", SUP), ("NO", {})], "u--"),
         "triplet": ([("3", SUP), ("P*", {})], "u--"), "middle dot": ([("·", SUP), ("NO", {}), ("2", SUB)], "u--d"), "nu": ([("hν", {"italic": True}), ("2", SUB)], "--d"),
         "Delta": ([("ΔΔ", {}), ("G", {}), ("3", SUP)], "---u"), "end": ([("O", {}), ("2", SUB), ("•−", SUP)], "-duu"), "astral": ([("𝛼", SUP), ("NO", {}), ("2", SUB)], "u--d"),
         "plain": ([("*", SUP), ("NO", {}), ("2", SUB)], "u--d")}
step = steps = Steps()
KET = "document.querySelector('#kframe').contentWindow.ketcher"


def ket(*texts):
    nodes = [{"type": "text", "boundingBox": {"x": 1, "y": -2 * i, "z": 0, "width": 1.2, "height": 0.5}, "paragraphs": [{"parts": [{"text": t, **f} for t, f in parts]}]} for i, parts in enumerate(texts)]
    return json.dumps({"ket_version": "2.0.0", "root": {"nodes": nodes}})


def show(pg, *texts):
    pg.evaluate(f"k => {KET}.setMolecule(k)", ket(*texts))
    wait_for_js(pg, f"{KET}.editor.struct().texts.size === {len(texts)}", 30000)


def save(pg, fmt):
    with pg.expect_download() as d: export_click(pg, fmt)
    return Path(d.value.path()).read_bytes()


def heights(svg):
    y = [float(v) for v in re.findall(r'<use [^>]*\by="([\d.-]+)"', svg)]
    return y


with sync_playwright() as pw:
    run = Run(port=free_port(), wd=tempfile.mkdtemp(prefix="draw_text_"))
    try:
        pg = run.page(pw, draw_cards=True, viewport={"width": 1280, "height": 800})
        pg.click("#nav [data-v=draw]"); wait_for_js(pg, "window.TPDraw?.ready()", 60000)
        def each():
            for name, (parts, want) in CASES.items():
                show(pg, parts)
                y = heights(save(pg, "svg").decode())
                assert len(y) == len(want), (name, y)
                line = y[want.index("-")]
                got = "".join("-" if abs(v - line) < 0.5 else "u" if v < line else "d" for v in y)
                assert got == want, (name, got, want, y)
        step("every subscript and superscript stays on its own letters in the SVG", each)
        def together():
            show(pg, *[p for p, _ in CASES.values()])
            before = json.loads(pg.evaluate(f"{KET}.getKet()"))
            png = save(pg, "png"); assert png[:8] == b"\x89PNG\r\n\x1a\n" and len(png) > 5000, len(png)
            assert not pg.is_visible("#ex-warn")
            texts = [n for n in json.loads(save(pg, "ket"))["root"]["nodes"] if n["type"] == "text"]
            assert texts == [n for n in before["root"]["nodes"] if n["type"] == "text"] and all("paragraphs" in n for n in texts), "the drawing itself does not change"
        step("all of them in one PNG, and the .ket keeps them as they were written", together)
        def named():
            show(pg, CASES["plain"][0], CASES["Delta"][0])
            pg.evaluate(f"""() => {{ const s = {KET}.structService, f = s.generateImageAsBase64; s.generateImageAsBase64 = (k, ...a) => k.includes("Δ") ? Promise.reject(new Error("basic_string")) : f(k, ...a); }}""")
            export_click(pg, "png"); wait_for_js(pg, "!document.querySelector('#ex-warn').hidden", 30000)
            assert "ΔΔG3" in pg.inner_text("#ex-warn") and "basic_string" not in pg.inner_text("#ex-warn"), pg.inner_text("#ex-warn")
        step("a text that cannot be drawn is named", named)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
for s in steps: print(s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
