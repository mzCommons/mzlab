"""Reference answers of the chromatogram list, the chromatogram arrays and the metadata of mzlab/reader/mzml.py for
crates/mzlab-core/tests/mzmlhead_parity.rs.

    python3 tools/mzmlhead_reference.py OUT [FILE.mzML ...]

Writes the synthetic files of tools/mzidx_reference.py in OUT/, their `.mzidx` and OUT/<stem>.head.json; prints the "<mzML path>" lines.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import mzidx_reference as ref  # noqa: E402
from mzlab.explore import Item  # noqa: E402
from mzlab.reader import mzidx  # noqa: E402
from mzlab.reader.mzml import Run  # noqa: E402


def main(argv) -> int:
    out = Path(argv[0])
    out.mkdir(parents=True, exist_ok=True)
    files = ref.synthetic(out) + [Path(a) for a in argv[1:]]
    for f in files:
        run = Run(f, index_path=out / (f.stem + ".mzidx"))
        mzidx.build(run, out / (f.stem + ".mzidx"))
        run.close()
        run = Run(f)
        it = Item(f.name, None, None, "x", f, run=run)
        chroms = []
        for c in run.chromatograms():
            t, y = run.chromatogram(c["index"])
            chroms.append({**c, "t": t.tolist(), "y": y.tolist(), "unit": run.chromatogram_unit(c["index"])})
        # msconvert calls the mAU of a SCIEX TWC "absorbance unit"; the engine corrects the name (crates/mzlab-core/src/mzmlhead/uvunit.rs)
        head = f.read_bytes().partition(b"<run ")[0]
        if b'accession="MS:1000615"' in head and b'accession="MS:1000562"' in head:
            for c in chroms:
                if c["id"] == "TWC" and c["unit"] == "absorbance unit":
                    c["unit"] = "mAU"
        md = run.metadata()
        (out / (f.stem + ".head.json")).write_text(json.dumps({"chroms": chroms, "metadata": md, "header_polarity": it._header_polarity(), "nce": bool(run.nce),
                                                                "analyzers": sorted(run._ic.items())}), encoding="utf-8")
        print(f)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
