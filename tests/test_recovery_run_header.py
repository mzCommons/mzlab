"""tools/recovery_cases.py, case J7: the junk goes over the run header, found by the address it holds of itself (no build needed). The bench itself runs J7
in tests/test_recovery_cases.py: a read of it that ends with exit 0 and other data fails there."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import recovery_cases as rc  # noqa: E402


def test_the_junk_starts_where_the_run_header_names_itself(tmp_path):
    f = tmp_path / "x.raw"
    data = bytearray(12000)
    data[508:512] = data[1008:1012] = (1).to_bytes(4, "little")        # the first match does not hold its own address
    data[1000 + rc.RUN_HEADER_OWN:1008 + rc.RUN_HEADER_OWN] = (1000).to_bytes(8, "little")
    f.write_bytes(data)
    rc.damage_file(f, ("junk_run_header", 64), b"")
    assert f.read_bytes() == bytes(data[:1000]) + rc.JUNK * 64 + bytes(data[1064:])


def test_the_run_header_is_a_case_of_the_bench():
    assert ("junk_run_header", 4096) in [spec for _, _, spec in rc.CASES]
    assert not any(case == "J7" for case, _ in rc.KNOWN_SILENT)
