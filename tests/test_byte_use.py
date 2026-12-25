"""The maps and the counts of `tools/byte_use.py`, on invented files. The harness (`crates/mzlab-lettori/examples/byte_use.rs`) is replaced by one that knows which bytes it uses."""

import sqlite3
import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import byte_use  # noqa: E402
import byte_use_maps  # noqa: E402
from byte_use_sqlite import columns, sqlite_ranges  # noqa: E402


def side_table(rows):
    names = [(1, 0, b"Set Mass"), (3, 2, b"Aim X Position")]
    head = struct.pack("<4H24x", 32 + 48 * len(names), 1, 6, len(names))
    head += b"".join(struct.pack("<HHH42s", i + 1, code, at, name) for i, (code, at, name) in enumerate(names))
    return head + b"".join(struct.pack("<hf", *r) for r in rows)


def test_every_column_of_a_waters_table_is_a_field():
    data = side_table([(150, 1.5), (150, 2.5)])
    found = byte_use_maps.side_table(data)
    assert [data[a:a + n] for a, n in found["Aim X Position"]] == [struct.pack("<f", 1.5), struct.pack("<f", 2.5)]
    assert found["Set Mass"] == [(128, 2), (134, 2)]
    assert byte_use_maps.side_table(b"\0" * 200) is None


@pytest.mark.parametrize("without_rowid", [False, True])
def test_every_column_of_a_database_is_found_on_all_its_pages(tmp_path, without_rowid):
    base = sqlite3.connect(tmp_path / "a.tdf")
    base.execute(f"CREATE TABLE Frames (Name TEXT, Height REAL, Kind INTEGER, PRIMARY KEY (Name)){' WITHOUT ROWID' if without_rowid else ''}")
    rows = [(f"frame {i:05}", i + 0.5, 300 + i) for i in range(3000)]
    base.executemany("INSERT INTO Frames VALUES (?, ?, ?)", rows)
    base.commit()
    base.close()
    data = (tmp_path / "a.tdf").read_bytes()
    found = sqlite_ranges(data)
    assert sorted(data[a:a + n].decode() for a, n in found["Frames", "Name"]) == [r[0] for r in rows]
    assert sorted(struct.unpack(">d", data[a:a + n])[0] for a, n in found["Frames", "Height"]) == [r[1] for r in rows]
    assert sorted(int.from_bytes(data[a:a + n], "big") for a, n in found["Frames", "Kind"]) == [r[2] for r in rows]


def test_the_columns_of_a_table_do_not_include_its_constraints():
    assert columns('CREATE TABLE T (Id INTEGER PRIMARY KEY, -- one, two\n "Mz" REAL, K DECIMAL(3, 1), UNIQUE (Mz, K))') == ["Id", "Mz", "K"]


def test_the_bytes_of_a_run_are_shared_out_between_the_classes(tmp_path, monkeypatch):
    run = tmp_path / "run.raw"
    run.mkdir()
    (run / "_FUNC001.DAT").write_bytes(bytes(range(1, 101)))
    (run / "_FUNC001.STS").write_bytes(side_table([(150, 1.5), (150, 2.5)]))

    def ask(self, jobs):
        # the first member: only its first half is used; the second: nothing is, and only its head is read
        self.reads = [[(0, 100)], [(0, 128)]]
        return ["S" if any(m == 0 and a < 50 for m, a, _ in ranges) else "" for ranges, _ in jobs]

    monkeypatch.setattr(byte_use.Harness, "ask", ask)
    got = byte_use.measure(run, Path("harness"), 1)
    row = {r["field"]: r for r in got["rows"]}
    assert (row["bytes"]["sample"]["n"], row["bytes"]["sample"]["used"]) == (100, 50)
    assert (row["Set Mass"]["holds"], row["Aim X Position"]["holds"]) == ("same", "varies")
    count = byte_use.shares(got["rows"])
    assert sum(count.values()) == got["bytes"] == 240
    assert (count["used"], count["never read"], count["same"]) == (50, 8, 4)


def test_the_places_are_the_same_at_every_run_and_lie_in_the_ranges():
    ranges = [(0, 10, 5), (1, 100, 50)]
    some = byte_use.places(ranges, 20, "x")
    assert some == byte_use.places(ranges, 20, "x") and len(some) == 20
    assert all((m, n) in ((0, 1), (1, 1)) and (10 <= a < 15 if m == 0 else 100 <= a < 150) for m, a, n in some)
    assert len(byte_use.places(ranges, 900, "x")) == 55
