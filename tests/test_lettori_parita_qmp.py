"""Compare the CLI and site on a synthetic Quadera database with two mass channels."""
import struct

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, tools  # noqa: F401


def history_row(component, mass, currents, ticks):
    data = bytearray(80)
    struct.pack_into("<HII", data, 0, 29, component, component)
    struct.pack_into("<I", data, 44, int(mass is not None))
    struct.pack_into("<I2xH2xHI6xH", data, 56, len(currents), 1, 11, len(ticks), 3)
    offsets = [80] * 8
    for payload in (struct.pack("<d", mass) if mass else b"",
                    struct.pack(f"<{len(currents)}d", *currents),
                    struct.pack(f"<{len(ticks)}q", *ticks)):
        if payload:
            data.extend(struct.pack("<I8x", 0x80000000 | len(payload)) + payload)
        offsets.append(len(data))
    return data + struct.pack("<12HI", *reversed(offsets), 10, 0x1fffffff)


def database():
    header = bytearray(4096)
    header[1] = 1
    header[4:20] = b"Standard Jet DB\0"
    header[20] = 1
    rows = [
        history_row(1, None, [3e-9, 2e-9], [100, 10000000]),
        history_row(2, None, [4e-9, 5e-9], [200, 20000000]),
        history_row(3, 20, [5e-9], [20000000]),
        history_row(4, 10, [2e-9], [10000000]),
    ]
    table = bytearray(4096)
    table[0], table[16], table[45] = 2, len(rows), 29
    pos = 63 + 25 * 29
    names = ["MeasureDataHistoryID", "DeviceComponentDataID"] + [f"Field{i}" for i in range(24)]
    for name in names + [f"MeasureDataHistory{axis}DataBlob" for axis in "ZYX"]:
        encoded = name.encode("utf-16-le")
        struct.pack_into("<H", table, pos, len(encoded))
        table[pos + 2:pos + 2 + len(encoded)] = encoded
        pos += 2 + len(encoded)
    page = bytearray(4096)
    page[0], page[4], page[12] = 1, 1, len(rows)
    end = len(page)
    for i, row in enumerate(rows):
        page[end - len(row):end] = row
        end -= len(row)
        struct.pack_into("<H", page, 14 + 2 * i, end)
    return header + table + page


def test_quadera_equals_cli(tools):
    ds = tools["tmp"] / "invented.qmp"
    ds.write_bytes(database())
    cli = da_cli(tools, "qmp", ds)
    wasm = da_wasm(tools, "misc", ds)
    assert cli.count(b"<chromatogram ") == 2
    assert b"Q1=10" in cli and b"Q1=20" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_quadera_cut_keeps_the_surviving_channel(tools):
    ds = tools["tmp"] / "short.QMP"
    # The first Jet slot ends at the page boundary. The other slots survive.
    ds.write_bytes(database()[:-1])
    cli = da_cli(tools, "qmp_cut", ds, code=3)
    wasm = da_wasm(tools, "misc", ds)
    assert cli.count(b"<chromatogram ") == 1
    assert b'id="Channel 2"' in cli
    assert b"Q1=" not in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
