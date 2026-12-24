"""`fill_time.wiff` of tools/wiff_riferimento.py: the fill time of the linear ion trap (`ExperimentHeaderQTrapEX` and the scale of each block). A survey scan with
a fixed fill time and a product-ion scan with a dynamic one. Invented numbers."""
import struct

from wiff_dispersione import counted_range

STEP, RATE, REFERENCE = 0.05, 1000.0, 20.0  # Da, Da/s, ms


def trap(dynamic) -> bytes:
    d = bytearray(136)
    struct.pack_into("<dId", d, 36, RATE, 0 if dynamic else 1, REFERENCE)
    return bytes(d)


def ranges(*fills):
    """The ranges of a block, one for each fill time (ms): one count is worth less in a range filled for longer."""
    step_ms = STEP / RATE * 1000.0
    return [[100.0 + 100.0 * i, 200.0 + 100.0 * i, STEP, REFERENCE * 1000.0 / (t * step_ms)] for i, t in enumerate(fills)]


def fill_time(out, writer, header):
    def head(code, prec):
        d = bytearray(header(code, prec))
        d[176:180] = struct.pack("<I", 1)
        return bytes(d)
    method = {"Experiment0/ExperimentHeader": head(15, 30.0), "Experiment1/ExperimentHeader": head(11, 253.1),
              "Experiment0/ExperimentHeaderQTrapEX": trap(False), "Experiment1/ExperimentHeaderQTrapEX": trap(True),
              "Experiment0/MassRangeEx/MassRangeEx": counted_range([(100.0, 300.0, STEP, (60.0, 10.0, 0.0, 0.0))]),
              "Experiment1/MassRangeEx/MassRangeEx": counted_range([(100.0, 300.0, STEP, (60.0, 35.0, 0.0, 0.0))])}
    points = [(200, 3), (1000, 40), (2600, 7)]
    # the product-ion scans: 80 ms, 160 ms, and ranges filled for different times (no one time for the scan)
    products = [ranges(80.0, 80.0), ranges(160.0), ranges(80.0, 160.0)]
    blocks = []
    for c, r in enumerate(products):
        blocks += [("scan", points, 1000.0 * c, 50.0, ranges(REFERENCE, REFERENCE)), ("scan", points, 1000.0 * c + 100.0, 50.0, r)]
    w = writer()
    w.sample(1, blocks, method)
    w.save(out, "fill_time")
