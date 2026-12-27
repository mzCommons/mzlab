"""Synthetic .wiff + .wiff.scan pairs whose method has two periods (crates/mzlab-core/tests/wiff_periods.rs).

    python3 tools/wiff_periods.py OUT

Writes OUT/mrm.wiff(.scan): three cycles of an MRM experiment of two transitions, then four of one of three; OUT/sparse.wiff: the same counts with the
blocks of the second period sparse, as a scheduled run writes them.
OUT/scans.wiff: three full scans, then a period of a full scan and a product-ion scan, whose last cycle has the full scan only.
OUT/stopped.wiff: the MRM method, stopped in its first period, so the sample counts the rows of that one only. Three pairs the reader refuses with
`err.file.wiffPeriods`: OUT/uncounted.wiff (no `Rsrc`), OUT/tof.wiff (a TOF second period with a calibration for each scan) and OUT/ida.wiff (an IDA run).
OUT/tof_run.wiff: two periods of a TOF product-ion scan each, with one calibration for the run, as a QSTAR writes it.
OUT/second.wiff: OUT/scans.wiff with the pump as the first device of the method and the mass spectrometer as the second.
The rows of each period are in the `Rsrc` stream of the sample, as in a real file. Built with the Writer of wiff_riferimento.py; the numbers are
invented, no laboratory data is used.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wiff_riferimento import FULL, PRODUCT, Writer, header, ion_spray, mass_range, mrm_method  # noqa: E402

FIRST = [("mrm", [10.0 + k, 20.0 + k], 1000.0 * k, 30.0 + 2 * k) for k in range(3)]
SECOND = [("mrm", [5.0 + k, 0.0, 7.0 + k], 3500.0 + 500.0 * k, 12.0 + 2 * k) for k in range(4)]
# the number of transitions, a count, a run of one zero, a count
SPARSE = [("mrm", [-3.01, v[0], -1.01, v[2]], t, tic) for _, v, t, tic in SECOND]
SCANS = [("scan", FULL, 1000.0 * k, 1.0e5) for k in range(3)]
# a TOF scan: marker, first bin, a count, two empty bins, a count
TOF = [("raw", b"\xff" * 4 + struct.pack("<I", 400 + 8 * k) + bytes([5 + k, 0x82, 9, 0xFF]), 1000.0 * k, 14.0 + k) for k in range(5)]
PAIRS = [("scan", PRODUCT if k % 2 else FULL, 3500.0 + 250.0 * k, 2.0e5) for k in range(5)]


def transitions(q1: float, n: int) -> bytes:
    return mrm_method([(q1 + j, 100.5 + j, 25.0, f"t{q1:.0f}_{j}", 30.0, 10.0, 20.0, 5.0) for j in range(n)])


def counts(*rows: int) -> bytes:
    """The `Rsrc` stream of a sample: the index rows of each period, then -1."""
    return bytes(40) + struct.pack(f"<{len(rows)}I", *rows) + b"\xff" * 4


def calibration(rows: int) -> bytes:
    """A `TOFCalibrationData` stream: the calibration of the run, then one for each of `rows` scans."""
    return bytes(32) + struct.pack("<ddII", 0.05, 10.0, 0, rows) + struct.pack("<ddI", 0.05, 10.0, 0) * rows


def bin_width(step: int) -> bytes:
    return bytes(56) + struct.pack("<I", step)


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    source = {"Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    mrm = source | {"Experiment0/ExperimentHeader": header(4, 0.0), "Experiment0/MassRangeEx/MassRangeEx": transitions(300.0, 2),
                    "Period1/Experiment0/ExperimentHeader": header(4, 0.0), "Period1/Experiment0/MassRangeEx/MassRangeEx": transitions(400.0, 3)}
    scans = source | {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment0/MassRangeEx/MassRangeEx": mass_range(10.0),
                      "Period1/Experiment0/ExperimentHeader": header(15, 30.0), "Period1/Experiment0/MassRangeEx/MassRangeEx": mass_range(10.0),
                      "Period1/Experiment1/ExperimentHeader": header(11, 210.5), "Period1/Experiment1/MassRangeEx/MassRangeEx": mass_range(35.0)}
    tof = scans | {"Period1/Experiment0/ExperimentHeader": header(8, 0.0)}
    tof_run = source | {"Experiment0/ExperimentHeader": header(9, 300.5), "Experiment0/ExperimentHeaderEx": bin_width(4),
                        "Period1/Experiment0/ExperimentHeader": header(9, 410.25), "Period1/Experiment0/ExperimentHeaderEx": bin_width(8)}
    cal, tick = "SampleSubtree/Sample1/TOFCalibrationData", {"SampleSubtree/Sample1/TDCInfo": bytes(32) + struct.pack("<dd", 0.5, 0.0)}
    rsrc, dde = "SampleSubtree/Sample1/Rsrc", "SampleSubtree/Sample1/DDERealTimeData"
    for name, rows, method, extra in [
        ("mrm", FIRST + SECOND, mrm, {rsrc: counts(3, 4)}),
        ("sparse", FIRST + SPARSE, mrm, {rsrc: counts(3, 4)}),
        ("scans", SCANS + PAIRS, scans, {rsrc: counts(3, 5)}),
        ("stopped", FIRST[:2], mrm, {rsrc: counts(2)}),
        ("uncounted", FIRST + SECOND, mrm, {}),
        ("tof", SCANS + PAIRS, tof, {rsrc: counts(3, 5), cal: calibration(8)} | tick),
        ("tof_run", TOF, tof_run, {rsrc: counts(3, 2), cal: calibration(0)} | tick),
        ("second", SCANS + PAIRS, scans, {rsrc: counts(3, 5)}),
        ("ida", SCANS + PAIRS, scans, {rsrc: counts(3, 5), dde: bytes(32 * 5)}),
    ]:
        w = Writer()
        w.sample(1, rows, method)
        w.streams |= extra
        if name == "second":
            w.streams = {p.replace("/DeviceMethod0/", "/DeviceMethod1/"): b for p, b in w.streams.items()}
            for k, (t, percent) in enumerate([(0.0, 5.0), (12.0, 95.0)]):
                w.streams[f"MethodSubtree/Method1/DeviceMethod0/LCPumpStep{k}/LCPumpStep"] = bytes(54) + struct.pack("<ff8xf", t, 250.0, percent) + bytes(16)
        w.save(out, name)


if __name__ == "__main__":
    main()
