"""Synthetic .wiff + .wiff.scan of an IDA run whose scans are stored as pairs (crates/mzlab-core/tests/wiff_pairs.rs).

    python3 tools/wiff_pairs.py OUT

Writes OUT/pairs.wiff(.scan): a 4000 QTRAP that describes itself only as a mass spectrometer in its `Component ID`, two cycles of a survey (EMS), an
enhanced resolution scan (ER, windows that overlap and measure one m/z two or three times) and a product-ion scan (EPI, Q1 at low resolution) of an
ion of charge 2. A scan block has no head: an f32 m/z and an f32 cps per point. The
second cycle takes no EPI: its row has no bytes, no ion current and a 1 where a point count goes, as SCIEX OS writes it. OUT/broken.wiff(.scan) is the
same pair with one intensity of the first survey changed and no IDA streams. The numbers are invented, no laboratory data is used.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wiff_riferimento import Writer, header  # noqa: E402

EMS = [[(300.5, 100.0), (410.25, 900.0), (520.75, 250.0)], [(300.5, 120.0), (410.25, 1100.0)]]
ER = [[(409.5, 10.0), (410.25, 80.0), (411.0, 30.0), (408.0, 5.0), (409.75, 12.0), (410.25, 120.0)],
      [(410.0, 60.0), (410.5, 70.0), (410.0, 20.0), (410.0, 100.0)]]
EPI = [[(120.25, 40.0), (250.5, 60.0)], []]
IONS = [(520.75, 0), (410.25, 2), (300.5, 3)]  # what the surveys proposed: m/z and the charge an ER scan gave it (0 not known)
SLOTS = [2, 2, 1, 0]  # number of the ion each ER and EPI slot took, 0 for none
LOG = "Mass Spectrometer:4000 Q TRAP:0:,Config Table Version: 01,Component ID: Quadrupole LC/MS/MS Mass Spectr,Serial Number: S1"


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    rows = [("mrm", [v for p in scans[c] for v in p], 1000.0 * (3 * c + e), sum(y for _, y in scans[c]))
            for c in range(2) for e, scans in enumerate((EMS, ER, EPI))]
    w = Writer()
    w.sample(1, rows, {f"Experiment{e}/ExperimentHeader": header(code, 300.5, q1=q1) for e, (code, q1) in enumerate(((15, 1), (12, 3), (11, 0)))})
    w.streams["SampleSubtree/Sample1/DDERealTimeData"] = bytes(32) + b"".join(struct.pack("<dII16x", IONS[k - 1][0] if k else 0.0, k, 1 if k else 0) for k in SLOTS)
    w.streams["SampleSubtree/Sample1/DDERealTimeDataEx"] = bytes(32) + b"".join(struct.pack("<IdIH58x", k + 1, mz, 1000, z) for k, (mz, z) in enumerate(IONS))
    w.streams["SampleSubtree/Sample1/Log"] = b"\0\0" + LOG.encode("utf-16le") + b"\0\0"
    idx = bytearray(w.streams["SampleSubtree/Sample1/Idx"])
    for k in range(6):  # the highest intensity of the scan, or 1 for the row with no bytes
        top = max((y for _, y in (EMS, ER, EPI)[k % 3][k // 3]), default=1.0)
        idx[32 + k * 54 + 26:32 + k * 54 + 34] = struct.pack("<d", top)
    w.streams["SampleSubtree/Sample1/Idx"] = bytes(idx)
    w.save(out, "pairs")
    # no IDA streams: an IDA row states no point count, and the check of a block that does not add up needs one
    for name in ("DDERealTimeData", "DDERealTimeDataEx"):
        del w.streams[f"SampleSubtree/Sample1/{name}"]
    at = w.table[0][1] + 24 + 4  # the intensity of the first point
    w.scan[at:at + 4] = struct.pack("<f", 5000.0)
    w.save(out, "broken")


if __name__ == "__main__":
    main()
