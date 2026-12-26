"""The Windows 7 package: the import check catches what stops a program there, the launcher keeps one address, the zip is complete."""
import importlib.util
import struct
import zipfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("win7_package", ROOT / "tools" / "win7_package.py")
w7 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(w7)


def program(table, wide=True):
    """A PE file with only headers and an import table, one section mapped at 0x1000."""
    body, fixes = bytearray(20 * (len(table) + 1)), []
    for i, (lib, names) in enumerate(table.items()):
        cells = []
        for n in names:
            cells.append(0x1000 + len(body))
            body += b"\0\0" + n.encode() + b"\0"
        name = 0x1000 + len(body)
        body += lib.encode() + b"\0"
        fixes.append((i, 0x1000 + len(body), name))
        body += struct.pack(f"<{len(cells) + 1}{"Q" if wide else "I"}", *cells, 0)
    for i, cells, name in fixes:
        struct.pack_into("<IIIII", body, 20 * i, cells, 0, 0, name, cells)
    head = bytearray(0x200)
    struct.pack_into("<I", head, 0x3C, 0x40)
    head[0x40:0x44] = b"PE\0\0"
    struct.pack_into("<H", head, 0x46, 1)
    struct.pack_into("<H", head, 0x54, 240)
    struct.pack_into("<H", head, 0x58, 0x20B if wide else 0x10B)
    struct.pack_into("<I", head, 0x58 + (120 if wide else 104), 0x1000)
    struct.pack_into("<IIII", head, 0x58 + 240 + 8, len(body), 0x1000, len(body), 0x200)
    return bytes(head + body)


@pytest.mark.parametrize("wide", [True, False])
def test_reads_the_import_table(wide):
    table = {"KERNEL32.dll": ["CreateFileW", "Sleep"], "bcrypt.dll": ["BCryptGenRandom"]}
    assert w7.imports(program(table, wide)) == {"kernel32.dll": ["CreateFileW", "Sleep"], "bcrypt.dll": ["BCryptGenRandom"]}
    with pytest.raises(ValueError):
        w7.imports(b"MZ" + b"\0" * 200)


def test_names_what_windows_7_lacks(tmp_path):
    exe = tmp_path / "a.exe"
    exe.write_bytes(program({"kernel32.dll": ["Sleep", "GetSystemTimePreciseAsFileTime"], "api-ms-win-core-synch-l1-2-0.dll": ["WaitOnAddress"]}))
    assert w7.missing_in_win7(w7.imports(exe.read_bytes())) == ["api-ms-win-core-synch-l1-2-0.dll: WaitOnAddress", "kernel32.dll: GetSystemTimePreciseAsFileTime"]
    assert w7.main(["check", str(exe)]) == 1


def test_zip_holds_program_launcher_and_site(tmp_path):
    exe, site, out = tmp_path / "a.exe", tmp_path / "site", tmp_path / "o.zip"
    exe.write_bytes(program({"kernel32.dll": ["Sleep"]}))
    (site / "static").mkdir(parents=True)
    (site / "index.html").write_text("x")
    (site / "static" / "a.js").write_text("y")
    assert w7.main(["zip", str(exe), str(site), str(out)]) == 0
    with zipfile.ZipFile(out) as z:
        assert set(z.namelist()) == {"mzLab/mzlab-cli.exe", "mzLab/mzLab.cmd", "mzLab/README.txt", "mzLab/remove.cmd", "mzLab/firefox-settings.js", "mzLab/site/index.html", "mzLab/site/static/a.js"}
        cmd = z.read("mzLab/mzLab.cmd").decode("ascii")
    assert f"--port {w7.PORT}" in cmd and f"127.0.0.1:{w7.PORT}/" in cmd   # another port would hide the settings the browser keeps by address
    assert "\n" not in cmd.replace("\r\n", "")
