"""Synthetic UNIFI package for the browser reader: two injections with one function each (docs/agenti/waters-uep.md). The points are stored without packing."""
import struct

SCANS = 6


def value(k):
    return 1000 + 10 * k


def _function(rows, data, in_block):
    at = [8000 + 7000 * i for i in range(12)]
    mz = [(5 + p / 2000) ** 2 for p in at]
    text = lambda v: ",".join(map(repr, v))
    columns = "".join(f'<{n} dataType="{t}"/>' for n, t in (("rtVector", "double"), ("ticVector", "double"), ("bpIntensityVector", "double")))
    counts = "".join(f'<countVector label="{n}" dataType="long"/>' for n in ("compressedIndexBlock", "compressedIntensityBlock", "compressedErrorBlock"))
    inner = "".join(f'<stream location="{where}" name="{n}"><{v} dataType="{t}"/></stream>' for n, where, v, t in (
        ("scansInBlockStream", rows, "scanSizeVector", "int"), ("indexRepairStream", rows, "indexRepairVector", "int"), ("intensityRepairStream", rows, "intensityRepairVector", "int"),
        ("compressedIndexBlock", data, "massIndexBytes", "byte"), ("compressedIntensityBlock", data, "intensityBytes", "byte"), ("compressedErrorBlock", data, "errorBytes", "byte")))
    return (f'<channel dataDescription="MS_SCANNING_BLOCKED" derived="false"><channelName>1: MS</channelName><channelNumber>1</channelNumber><massAnalyser>QTOF</massAnalyser>'
            f'<ionisationMode>+</ionisationMode><referenceMOverZs>{text(mz)}</referenceMOverZs><observedPositions>{text(at)}</observedPositions>'
            f'<observedPositionErrors>{text([0.1] * 12)}</observedPositionErrors><stream location="{rows}" compression="2">{columns}{counts}'
            f'<countVector label="scansInBlockStream" dataType="int"><calculation><coefficients>{in_block}</coefficients></calculation></countVector>{inner}</stream></channel>')


def _streams():
    rows = data = b""
    for k in range(SCANS):
        blocks = [b"\1\0\0\0" + b for b in (struct.pack("<3H", 20000, 1, 1), struct.pack("<3h", 100, value(k) - 100, 100 - value(k)), b"\0" * 3)]
        rows += struct.pack("<3d3q3i", 0.1 * (k + 1), value(k) + 200, value(k), *map(len, blocks), 3, 0, 0)
        data += b"".join(blocks)
    return rows, data


def _lock_table(rows):
    """The channel of UNIFI's table of the lock mass, in the item `rows`."""
    columns = "".join(f'<{n} dataType="double"/>' for n in ("rtVector", "referenceMassVector", "massVector"))
    return f'<channel dataDescription="GENERIC" derived="true"><stream location="{rows}">{columns}</stream></channel>'


def package(names=("Later", "Earlier"), in_block=1, lock=None):
    """The injections in the order of `names`, each an hour before the one before it; `lock`: the measured over the true m/z of the lock mass, in a table."""
    out, index = b"WATERSPACKAGE".ljust(100), "<index>"
    for i, name in enumerate(names):
        ident = lambda k: f"{(i + 1) * 256 + k:032X}"
        result = f"<result id=\"{ident(0)}\"><sampleName>{name}</sampleName><acquisitionStartTime>2031/02/03 {20 - i}:00:00.0 UTC</acquisitionStartTime></result>"
        rows, data = _streams()
        parts = [(f"{ident(0)}_InstanceData.xml", result.encode()), (f"{ident(1)}_SectionXml.xml", f"<channels xmlns=\"urn:x\">{_function(ident(2), ident(3), in_block)}{_lock_table(ident(4)) if lock else ''}</channels>".encode())]
        for k, body in ((2, rows), (3, data), *([(4, struct.pack("<3d", 0.1, 500, 500 * lock))] if lock else [])):
            parts += [(f"{ident(0)}_{ident(k)}.", body), (f"{ident(0)}_{ident(k)}._StreamMetaData.xml", f'<exportStreamMetaData streamID="{ident(k)}"><size>{len(body)}</size></exportStreamMetaData>'.encode())]
        for part, body in parts:
            index += f'<file name="\\Data\\{part}" start="{len(out)}" size="{len(body)}"/>'
            out += body
    for text in (index + "</index>", "<validation/>"):
        out += text.encode() + struct.pack("<I", len(text))
    return out
