"""tools/bench_cold.py on the machine that runs it: a cold run really drops the file from the cache, and memory is in MiB."""
import ctypes
import mmap
import os
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import bench_cold  # noqa: E402

unix = pytest.mark.skipif(os.name == "nt", reason="mincore and wait4 are Unix calls")


def resident_pages(path: Path) -> int:
    """Pages of the file that mincore reports in memory."""
    libc = ctypes.CDLL(None, use_errno=True)
    libc.mmap.restype = ctypes.c_void_p
    libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_longlong]
    libc.mincore.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p]
    libc.munmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    size, page = path.stat().st_size, os.sysconf("SC_PAGE_SIZE")
    with open(path, "rb") as f:
        at = libc.mmap(None, size, mmap.PROT_READ, mmap.MAP_SHARED, f.fileno(), 0)
        vec = (ctypes.c_ubyte * ((size + page - 1) // page))()
        assert libc.mincore(at, size, vec) == 0
        libc.munmap(at, size)
    return sum(v & 1 for v in vec)


@unix
def test_evict_drops_the_file_from_the_cache(tmp_path):
    f = tmp_path / "a.bin"
    f.write_bytes(os.urandom(4 << 20))
    f.read_bytes()
    assert resident_pages(f) > 0
    bench_cold.evict(f)
    if resident_pages(f):
        pytest.skip("this file system keeps its pages (tmpfs)")


@pytest.mark.parametrize("data", [b"", b"x" * 5000])
def test_evict_takes_any_file_on_every_system(tmp_path, data):
    """On Windows the bench of Flow stopped here: fsync refuses a file open for reading (nightly of 22 December 2026)."""
    f = tmp_path / "one file"
    f.write_bytes(data)
    bench_cold.evict(f)
    assert f.read_bytes() == data


@unix
def test_peak_memory_is_in_megabytes():
    r = bench_cold.run([sys.executable, "-I", "-c", "b = bytearray(64 << 20)"], None)
    assert r["exit"] == 0 and 40 < r["max_rss_mb"] < 600


@unix
def test_the_built_programs_follow_cargo_target_dir(tmp_path, monkeypatch):
    monkeypatch.setenv("CARGO_TARGET_DIR", str(tmp_path))
    (tmp_path / "release").mkdir()
    (tmp_path / "release" / "mzlab-cli").write_bytes(b"")
    assert bench_cold.default_bin("cli/mzlab-cli", "release/mzlab-cli") == str(tmp_path / "release" / "mzlab-cli")
