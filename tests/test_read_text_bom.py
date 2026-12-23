"""UTF-16 LE/BE BOM and UTF-8 BOM decoding parity across CLI table readers and web TextDecoder rule."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLI = ROOT / "target" / "debug" / "mzlab-cli"
MRM = ROOT / "mzlab" / "web" / "esempi" / "MRM-Sample-0min.mzML"


def _variants(tmp_path: Path, stem: str, text: str) -> dict[str, Path]:
    paths = {
        "utf8": tmp_path / f"{stem}_u8.tsv",
        "utf8_bom": tmp_path / f"{stem}_u8bom.tsv",
        "utf16le": tmp_path / f"{stem}_u16le.tsv",
        "utf16be": tmp_path / f"{stem}_u16be.tsv",
    }
    paths["utf8"].write_bytes(text.encode("utf-8"))
    paths["utf8_bom"].write_bytes(b"\xef\xbb\xbf" + text.encode("utf-8"))
    paths["utf16le"].write_bytes(b"\xff\xfe" + text.encode("utf-16-le"))
    paths["utf16be"].write_bytes(b"\xfe\xff" + text.encode("utf-16-be"))
    return paths


def test_cli_table_readers_accept_utf16_bom(tmp_path: Path):
    if not CLI.is_file():
        return
    # 1. sample import
    s_txt = "file\tsample\trole\tgroup\nMRM-Sample-0min.mzML\tS0\tblk\tA\n"
    sv = _variants(tmp_path, "samples", s_txt)
    ref_s = subprocess.run([str(CLI), "sample", "import", str(sv["utf8"]), str(MRM), "--json"], capture_output=True, text=True, check=False)
    for k, p in sv.items():
        r = subprocess.run([str(CLI), "sample", "import", str(p), str(MRM), "--json"], capture_output=True, text=True, check=False)
        assert (r.returncode, r.stdout) == (ref_s.returncode, ref_s.stdout), k
    # Invalid UTF-16 encoding must exit 3 (documented CSV error)
    bad = tmp_path / "bad_u16.tsv"
    bad.write_bytes(b"\xff\xfeA")
    rb = subprocess.run([str(CLI), "sample", "import", str(bad), str(MRM), "--json"], capture_output=True, text=True, check=False)
    assert rb.returncode == 3, (rb.returncode, rb.stderr)

    # 2. quant targets --dry-run
    t_txt = "id,mz,rt_min,rt_max,polarity,role\nT1,364.1,13.5,15.5,+,target\n"
    tv = _variants(tmp_path, "targets", t_txt)
    ref_t = subprocess.run([str(CLI), "quant", "targets", "--targets", str(tv["utf8"]), str(MRM), "--dry-run", "--json"], capture_output=True, text=True, check=True)
    for k, p in tv.items():
        r = subprocess.run([str(CLI), "quant", "targets", "--targets", str(p), str(MRM), "--dry-run", "--json"], capture_output=True, text=True, check=True)
        assert r.stdout == ref_t.stdout, k
    # Windows-1252 CSV byte 0xE9 (non-UTF-8) must still be accepted via lossy decoding, matching main.
    w1252 = tmp_path / "targets_1252.csv"
    w1252.write_bytes(b"id,mz,rt_min,rt_max,polarity,role\nCaf\xe9,364.1,13.5,15.5,+,target\n")
    rw = subprocess.run([str(CLI), "quant", "targets", "--targets", str(w1252), str(MRM), "--dry-run", "--json"], capture_output=True, text=True, check=True)
    assert "Caf" in rw.stdout and "364.1" in rw.stdout

    # 3. quant carryover
    samp = tmp_path / "samp.json"
    subprocess.run([str(CLI), "sample", "table", str(MRM), "--out", str(samp)], capture_output=True, text=True, check=True)
    a_txt = "file,id,area,state\nMRM-Sample-0min.mzML,T1,1000,DETECTED\n"
    av = _variants(tmp_path, "areas", a_txt)
    ref_a = subprocess.run([str(CLI), "quant", "carryover", str(av["utf8"]), "--samples", str(samp), "--json"], capture_output=True, text=True, check=True)
    for k, p in av.items():
        r = subprocess.run([str(CLI), "quant", "carryover", str(p), "--samples", str(samp), "--json"], capture_output=True, text=True, check=True)
        assert r.stdout == ref_a.stdout, k

    # 4. quant union
    u_txt = "id,mz,rt,area\n1,364.1,14.3,1000\n"
    uv = _variants(tmp_path, "union", u_txt)
    ref_u = subprocess.run([str(CLI), "quant", "union", str(uv["utf8"])], capture_output=True, text=True, check=True)
    for k, p in uv.items():
        r = subprocess.run([str(CLI), "quant", "union", str(p)], capture_output=True, text=True, check=True)
        assert r.stdout == ref_u.stdout, k

    # 5. table pair
    pv = _variants(tmp_path, "pair", u_txt)
    ref_p = subprocess.run([str(CLI), "table", "pair", str(pv["utf8"]), str(pv["utf8"]), "--json"], capture_output=True, text=True, check=True)
    for k, p in pv.items():
        r = subprocess.run([str(CLI), "table", "pair", str(p), str(p), "--json"], capture_output=True, text=True, check=True)
        assert r.stdout == ref_p.stdout, k


def test_web_table_upload_sites_decode_utf16_bom():
    for rel in (
        "flow/lazy/flow-import.js",
        "flow/lazy/flow-meta-grid.js",
        "flow/lazy/flow-liste.js",
        "mzlab/web/liste-target.js",
        "mzlab/web/tabella.js",
    ):
        src = (ROOT / rel).read_text(encoding="utf-8")
        assert 'new TextDecoder("utf-16le"' in src and 'new TextDecoder("utf-16be"' in src, rel
