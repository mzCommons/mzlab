"""tools/recovery_cases.py: the judgement of a read and the damages it applies (no build needed), then the whole bench on a small synthetic `.raw` with the
release CLI: no case may crash, poison the cache or end with a refusal that has no key (the cases that end silent are in KNOWN_SILENT, with the reason)."""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tests"))
import recovery_cases as rc  # noqa: E402
from cargo_util import build, cli_bin  # noqa: E402


def test_judge_reads_the_exit_code_and_the_key():
    ref = {"a": "1", "b": "2"}
    assert rc.judge("convert", (0, "", dict(ref)), ref)["outcome"] == "same"
    assert rc.judge("convert", (0, "", {"a": "1", "b": "9"}), ref) == {"outcome": "silent", "code": 0, "changed": 1, "missing": 0}
    assert rc.judge("convert", (3, "warn.file.truncated", {"a": "1"}), ref)["outcome"] == "partial"
    assert rc.judge("convert", (3, "", {"a": "1"}), ref)["outcome"] == "unnamed"
    assert rc.judge("info", (4, "err.file.rawTruncated", None), ref) == {"outcome": "refused", "code": 4, "key": "err.file.rawTruncated"}
    assert rc.judge("info", (4, "", None), ref)["outcome"] == "unnamed"
    assert rc.judge("info", (-9, "", None), ref)["outcome"] == "crash"
    assert rc.judge("info", (7, "err.run.internal", None), ref)["outcome"] == "crash"


def test_a_case_fails_only_for_an_unknown_silent_read(monkeypatch):
    row = {"case": "J1", "outcome": "silent", "by_op": {"info": "same", "convert": "silent"}}
    assert rc.unexpected(row)                                      # no silent read is allowed now
    monkeypatch.setitem(rc.KNOWN_SILENT, ("J1", "convert"), "a reason")
    assert not rc.unexpected(row)                                  # in KNOWN_SILENT
    assert rc.unexpected({**row, "case": "J9"})
    assert rc.unexpected({"case": "X", "outcome": "poisoned", "by_op": {"info": "poisoned"}})
    assert not rc.unexpected({"case": "C2", "outcome": "refused", "by_op": {"info": "refused"}})


def test_damages_touch_only_the_copy(tmp_path):
    f = tmp_path / "x.raw"
    f.write_bytes(bytes(range(256)) * 8)
    other = bytes(255 - b for b in range(256)) * 8
    rc.damage_file(f, ("cut", 0.5), other)
    assert f.stat().st_size == 1024
    f.write_bytes(bytes(2048))
    rc.damage_file(f, ("junk", 0.5, 16), other)
    assert f.read_bytes()[1024:1040] == rc.JUNK * 16 and f.stat().st_size == 2048
    st = f.stat()
    rc.damage_file(f, ("swap_same_stat",), other)
    assert f.read_bytes() == other[:2048] and f.stat().st_mtime_ns == st.st_mtime_ns


def test_norm_drops_what_follows_the_bytes():
    doc = {"file": "a", "items": [{"sha256": "x", "scans": 3, "partial": {"read": 1}}]}
    assert rc.norm(json.dumps(doc)) == {"items": [{"scans": 3}]}
    assert rc.norm("not json") is None


def test_the_bench_on_a_small_synthetic_raw(tmp_path):
    cli = cli_bin()
    build("-p", "mzlab-lettori", "--features", "thermo", "--example", "thermo_synthetic")
    synth = ROOT / "target" / "release" / "examples" / ("thermo_synthetic" + (".exe" if os.name == "nt" else ""))
    assert synth.exists(), "thermo_synthetic was not built"
    r = subprocess.run([sys.executable, "-I", str(ROOT / "tools" / "recovery_cases.py"), "run", "--cli", str(cli), "--synth", str(synth), "--work", str(tmp_path),
                        "--scans", "400", "--json"], capture_output=True, text=True, env={**os.environ, "PYTHONPATH": ""})
    assert r.stdout, r.stderr[-2000:]
    doc = json.loads(r.stdout)
    assert doc["bad"] == [] and r.returncode == 0, r.stdout[-2000:]
    got = {c["case"]: c["outcome"] for c in doc["cases"]}
    assert got["C5"] == "refused" and got["I1"] == "same" and got["K1"] == "same" and got["R1"] == "same"
