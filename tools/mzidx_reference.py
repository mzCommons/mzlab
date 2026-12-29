"""Reference `.mzidx` files built by the Python builder, for the parity test of the Rust builder (crates/mzlab-core/tests/mzidx_parity.rs).

    python3 tools/mzidx_reference.py OUT [FILE.mzML ...]

Writes the synthetic mzML files (as tests/test_mzidx.py) in OUT/, builds OUT/<stem>.mzidx for them and for the given files, and prints
"<mzML path>" lines. No compound names.
`compact` makes of it what only the Rust engine writes and reads: with 32-bit m/z and intensities above level 1 where nothing is lost, and each peak of a
file with both polarities once (docs/agenti/mzidx.md, mzidx-shared.md).
"""
import json
import sys
import zlib
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import dati_sintetici as ds  # noqa: E402
import synthetic_data_msn as dm  # noqa: E402
from mzlab.reader import mzidx  # noqa: E402
from mzlab.reader.mzml import Run  # noqa: E402


def synthetic(p: Path) -> list[Path]:
    ds.full_scan(p / "full.mzML", 0, np.random.default_rng(1))
    ds.full_scan(p / "neg.mzML", 0, np.random.default_rng(5), neg=True)
    ds.ms2(p / "ms2.mzML", np.random.default_rng(2))
    ds.mrm(p / "mrm.mzML", 1.0, np.random.default_rng(3), 1)
    ds.mixed_ida(p / "ida.mzML", np.random.default_rng(4))
    ds.mixed_polarity(p / "pol.mzML", np.random.default_rng(6))
    ds.long_polarity(p / "pol_long.mzML", np.random.default_rng(12))
    ds.long_polarity(p / "pol_few.mzML", np.random.default_rng(13), every=6)
    wide(p / "wide.mzML", np.random.default_rng(14))
    ds.hr_dda(p / "hr.mzML", np.random.default_rng(7))
    ds.full_scan_profile(p / "prof.mzML", 0, np.random.default_rng(8))
    ds.full_scan(p / "press.mzML", 0, np.random.default_rng(9), pressure=True)
    ds.full_scan(p / "press_psi.mzML", 0, np.random.default_rng(9), pressure="psi")
    ds.full_scan(p / "press_counts.mzML", 0, np.random.default_rng(9), pressure="counts")
    ds.mixed_mrm_epi(p / "mre.mzML", np.random.default_rng(10))
    dm.ms2_ms3(p / "ms23.mzML", np.random.default_rng(11))
    return sorted(p.glob("*.mzML"))


def wide(path: Path, rng) -> None:
    """MS2 in both polarities with m/z and intensities that are exact 32-bit numbers, and MS3 where only the intensities are."""
    grid = np.arange(100.0, 600.0, 1.0)
    specs = []
    for i in range(300):
        level = 3 if i >= 240 else 2
        mz = grid + rng.integers(0, 4, grid.size) * 0.25 + (0.1 if level == 3 else 0.0)
        it = np.round(rng.lognormal(6, 1, grid.size))
        specs.append(ds._spec(i, 0.5 + i * 0.05, mz, it, level=level, prec=300.25, ce=30, neg=i % 2 == 1))
    ds._write(path, specs, [])


def narrowed(section: dict, arrays: dict) -> list[str]:
    """The arrays of a section above level 1 whose every value is exactly a 32-bit number."""
    if section["level"] < 2 or not section["n_peaks"]:
        return []
    return [k for k in ("mz", "inten") if np.frombuffer(arrays[k], "<f8").astype("<f4").astype("<f8").tobytes() == arrays[k]]


def compact(path: Path) -> None:
    """Version 7 of the index `path` when an array can be stored in 32 bits; else version 6 when a section with at least a block and a quarter of the
    peaks of the first section of its level reads them there; else the file stays as it is."""
    b = path.read_bytes()
    magic, _ver, flags, meta_off, meta_len, scans_off, scans_len, _total = mzidx.HEADER.unpack(b[:mzidx.HEADER.size])
    meta, sections = json.loads(b[meta_off:meta_off + meta_len]), []
    out = bytearray(mzidx.HEADER.size)

    def put(data: bytes) -> int:
        out.extend(b"\0" * (-len(out) % mzidx.ALIGN))
        out.extend(data)
        return len(out) - len(data)

    for s in meta["sections"]:
        arrays = {k: b[s["off"][k]:s["off"][k] + size] for k, size in mzidx._sizes(s)}
        narrow = narrowed(s, arrays)
        sums = dict(s["crc32"])
        for k in narrow:
            arrays[k] = np.frombuffer(arrays[k], "<f8").astype("<f4").tobytes()
            sums[k] = zlib.crc32(arrays[k])
        extra = {"narrow": narrow} if narrow else {}
        t = next((i for i, x in enumerate(sections) if x["level"] == s["level"]), None)
        whole = sections[t] if t is not None else s
        if t is None or s["n_peaks"] < mzidx.BLOCK or s["n_peaks"] * 4 < whole["n_peaks"]:
            sections.append({**s, "off": {k: put(a) for k, a in arrays.items()}, "crc32": sums, **extra})
            continue
        off = {k: whole["off"][k] if k in ("mz", "inten", "pos") else put(a) for k, a in arrays.items()}
        crc = {**sums, **{k: whole["crc32"][k] for k in ("mz", "inten", "pos")}}
        extra = {"narrow": whole["narrow"]} if "narrow" in whole else {}
        ids = np.frombuffer(out, "<i8", whole["n_scans"], whole["off"]["scan_ids"])
        own = np.isin(ids, np.frombuffer(arrays["scan_ids"], "<i8"))[np.frombuffer(out, "<i4", whole["n_peaks"], whole["off"]["pos"])]
        before = np.r_[0, np.cumsum(own)][:-1:mzidx.BLOCK].astype("<u8").tobytes()
        del ids
        sections.append({**s, "off": off, "crc32": crc, **extra, "shared": {"table": t, "before": put(before), "crc32": zlib.crc32(before)}})
    version = 7 if any("narrow" in s for s in sections) else 6 if any("shared" in s for s in sections) else 0
    if not version:
        return
    rows = put(b[scans_off:scans_off + scans_len])
    text = json.dumps({**meta, "version": version, "sections": sections}, separators=(",", ":")).encode()
    out.extend(text)
    out[:mzidx.HEADER.size] = mzidx.HEADER.pack(magic, version, flags, len(out) - len(text), len(text), rows, scans_len, len(out))
    path.write_bytes(out)


def main(argv) -> int:
    out = Path(argv[0])
    out.mkdir(parents=True, exist_ok=True)
    files = synthetic(out) + [Path(a) for a in argv[1:]]
    for f in files:
        run = Run(f, index_path=out / (f.stem + ".mzidx"))
        mzidx.build(run, out / (f.stem + ".mzidx"))
        run.close()
        compact(out / (f.stem + ".mzidx"))
        print(f)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
