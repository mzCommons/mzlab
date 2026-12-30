"""Synthetic `.wiff` files of the first Analyst QS programs, which hold their own spectra (crates/mzlab-core/src/wiff/embedded.rs), beside the ordinary pair with the same scans. Invented numbers.

    python3 tools/wiff_embedded.py OUT

pair.wiff + pair.wiff.scan  three samples, the second with no scan
inside.wiff                 the same blocks in a stream `Scan` of each sample, no table of the sections
long.wiff                   as inside.wiff, with 256 bytes of header on every stream of the samples and of the methods
tof.wiff                    a TOF sample with long headers: tokens from the first byte, one calibration for the run, no tick stated
tof_wide.wiff               the same with bins two ticks wide and the tick stated
"""
import copy
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cfb_write  # noqa: E402
import wiff_riferimento as wr  # noqa: E402

TOF = [bytes([0xFC, 200, 5, 0x82, 9]), bytes([0xFD, 0x10, 0x27, 0x7C, 200, 1]), b""]  # the tokens of three scans; the last one has no ion
WIDE = [bytes([0xFC, 199, 5, 0x81, 9]), bytes([0xFD, 0x0F, 0x27, 0x7C, 200, 0x81, 1]), b""]  # the same with a point at every second tick at most


def table_of_samples(version, head):
    """`SampleSubtree/SampleTable`: its version tells the length of the headers."""
    return struct.pack("<II", 0, version) + bytes(head - 8) + b"\x01\x00\x00\x00"


def long_heads(streams):
    """Every stream of the samples and of the methods with 224 more bytes of header."""
    trees = ("SampleSubtree/", "MethodSubtree/")
    return {p: b[:32].ljust(32, b"\0") + bytes(224) + b[32:] if p.startswith(trees) and not p.endswith("/SampleTable") else b for p, b in streams.items()}


def inside(w):
    """The streams of `w` with each section of its scan file as the stream `Scan` of the sample."""
    s, ends = copy.copy(w.streams), [b for _, b in w.table[1:]] + [len(w.scan)]
    for (n, base), end in zip(w.table, ends):
        s[f"SampleSubtree/Sample{n}/Scan"] = bytes(32) + bytes(w.scan[base + 24:end])
    s.pop("SampleSubtree/SampleIdxTable", None)
    return s


def tof(tokens=TOF, step=1):
    blocks = [b.ljust(-(-len(b) // 4) * 4, b"\0") for b in tokens]
    idx, off = bytearray(32), 0
    for k, b in enumerate(blocks):
        idx += wr.idx_row(off, len(b), 1000.0 * (k + 1), 10.0 if b else 0.0, 2)  # no block, no ion current, as in every real file
        off += len(b)
    ex = bytearray(60)
    struct.pack_into("<I", ex, 56, step)
    return {
        "SampleSubtree/SampleTable": table_of_samples(1, 256),
        "SampleSubtree/Sample1/Idx": bytes(idx),
        "SampleSubtree/Sample1/Scan": bytes(32) + b"".join(blocks),
        "SampleSubtree/Sample1/TOFCalibrationData": bytes(32) + struct.pack("<ddII", 0.004, 5.0, 0, 0),
        "MethodSubtree/Method1/DeviceMethod0/Period0/Experiment0/ExperimentHeader": wr.header(8, 0.0),
        "MethodSubtree/Method1/DeviceMethod0/Period0/Experiment0/ExperimentHeaderEx": bytes(ex),
    }


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    w, method = wr.Writer(joined=True), {"Experiment0/ExperimentHeader": wr.header(15, 30.0), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": wr.ion_spray(5500.0)}
    for n, scans in ((1, 5), (2, 0), (3, 4)):
        w.sample(n, [("scan", [(50 + k, 200), (300, 341 + n), (301, 7000 * n)], 2000.0 * k, 7541.0 * n) for k in range(scans)], method)
    ins = inside(w)
    w.save(out, "pair")
    cfb_write.write(ins, out / "inside.wiff")
    cfb_write.write(long_heads({**ins, "SampleSubtree/SampleTable": table_of_samples(0, 256)}), out / "long.wiff")
    cfb_write.write(long_heads(tof()), out / "tof.wiff")
    tick = {"SampleSubtree/Sample1/TDCInfo": bytes(32) + struct.pack("<dd", 0.625, 0.0)}
    cfb_write.write(long_heads({**tof(WIDE, 2), **tick}), out / "tof_wide.wiff")


if __name__ == "__main__":
    main()
