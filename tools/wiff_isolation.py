"""Synthetic `.wiff` pairs for the isolation tests of the `.wiff` reader (one broken unit never takes the healthy ones with it).

    python3 tools/wiff_isolation.py OUT

Writes into OUT/ (layout and writer of tools/wiff_riferimento.py, invented numbers, no laboratory data):
`sano`: three samples of three full scans each; `guasto`: the same bytes with every block of sample 1 marked `ffffffff` (a TOF block, damaged);
`mrm`: two MRM samples (10 and 4 cycles of 3 transitions); `mrm_nan`: the same with one f32 of cycle 5 of sample 1 a NaN; `mrm_taglio`: one MRM
sample of 10 cycles whose `.wiff.scan` ends inside cycle 7; `mrm_blank`: one of 10 cycles, 5 and 6 written over with zeros, 8 a true zero; `zeri`: sample 1 two full scans, sample 2 one scan block whose Idx rows are all zero;
`vuoto0`: sample 1 in the sample table at position 0 with no Idx stream (it acquired nothing), sample 2 two full scans; `mrm_base`: one MRM sample with
its method whose Idx rows hold the highest value of each cycle where a scan row holds its point count (newer acquisition software).
"""
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wiff_riferimento import FULL, LATE, Writer, header, ion_spray, mrm_method, scan_block  # noqa: E402

METHOD = {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
SCANS = [FULL, LATE, [(10 + k, 3 + k) for k in range(12)]]


def three(out: Path, name: str, broken: bool):
    w, starts = Writer(), []
    for n in (1, 2, 3):
        starts.append(len(w.scan) + 44)
        blocks = [("scan", SCANS[(n + k) % 3], 1000.0 * (k + 1), 10.0 * n + k) for k in range(3)]
        w.sample(n, blocks, METHOD)
    if broken:  # every block of sample 1 starts `ffffffff`: the lengths and the other samples stay byte for byte
        at = starts[0]
        for k in range(3):
            w.scan[at:at + 4] = b"\xff\xff\xff\xff"
            at += len(scan_block(SCANS[(1 + k) % 3]))
    w.save(out, name)


def mrm_values(cycles, seed):
    return [[float(seed * 100 + 10 * c + j + 1) for j in range(3)] for c in range(cycles)]


def mrm(out: Path):
    for name, bad in (("mrm", None), ("mrm_nan", math.nan)):
        w = Writer()
        for n, cycles in ((1, 10), (2, 4)):
            vals = mrm_values(cycles, n)
            if n == 1 and bad is not None:
                vals[4][1] = bad
            w.sample(n, [("mrm", v, 500.0 * (c + 1), sum(x for x in v if x == x)) for c, v in enumerate(vals)])
        w.save(out, name)
    w = Writer()
    vals = mrm_values(10, 1)
    vals[7] = [0.0] * 3  # a cycle that measured nothing: its Idx row says so
    w.sample(1, [("mrm", v, 500.0 * (c + 1), sum(v)) for c, v in enumerate(vals)])
    w.scan[44 + 12 * 4:44 + 12 * 6] = bytes(24)  # cycles 5 and 6 blank, their Idx rows as before
    w.save(out, "mrm_blank")
    w = Writer()
    w.sample(1, [("mrm", v, 500.0 * (c + 1), sum(v)) for c, v in enumerate(mrm_values(10, 1))])
    del w.scan[44 + 12 * 6 + 5:]  # cycles 1-6 whole, cycle 7 cut after 5 of its 12 bytes, 8-10 missing
    w.save(out, "mrm_taglio")


def mrm_base(out: Path):
    trs = [(300.5, 150.0, 50.0, "a", 40.0, 10.0, 25.0, 5.0), (300.5, 120.0, 50.0, "b", 40.0, 10.0, 30.0, 5.0), (210.25, 90.5, 50.0, "c", 30.0, 9.0, 15.0, 4.0)]
    method = {"Experiment0/ExperimentHeader": header(4, 0.0), "Experiment0/MassRangeEx/MassRangeEx": mrm_method(trs)}
    w, vals = Writer(), mrm_values(10, 1)
    w.sample(1, [("mrm", v, 500.0 * (c + 1), sum(v)) for c, v in enumerate(vals)], method)
    idx = bytearray(w.streams["SampleSubtree/Sample1/Idx"])
    for c, v in enumerate(vals):  # +26 of each 54-byte row: the highest value of the cycle
        struct.pack_into("<d", idx, 32 + 54 * c + 26, max(v))
    w.streams["SampleSubtree/Sample1/Idx"] = bytes(idx)
    w.save(out, "mrm_base")


def zeros(out: Path):
    w = Writer()
    w.sample(1, [("scan", FULL, 1000.0, 1.0), ("scan", LATE, 2000.0, 2.0)], METHOD)
    w.sample(2, [("scan", FULL, 1000.0, 1.0), ("scan", LATE, 2000.0, 2.0), ("scan", FULL, 3000.0, 3.0)], METHOD)
    w.streams["SampleSubtree/Sample2/Idx"] = bytes(32 + 3 * 54)
    w.save(out, "zeri")


def empty_at_zero(out: Path):
    w = Writer()
    w.sample(2, [("scan", FULL, 1000.0, 1.0), ("scan", LATE, 2000.0, 2.0)], METHOD)
    w.table.insert(0, (1, 0))  # the row of an injection that acquired nothing: position 0, no Idx stream
    w.streams["MethodSubtree/Method1/DeviceMethod0/Period0/Experiment0/ExperimentHeader"] = header(15, 30.0)
    w.save(out, "vuoto0")


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    three(out, "sano", False)
    three(out, "guasto", True)
    mrm(out)
    mrm_base(out)
    zeros(out)
    empty_at_zero(out)


if __name__ == "__main__":
    main()
