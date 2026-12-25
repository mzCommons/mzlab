"""Loading helpers of the Rust engine (rust-centroidi.js, rust-xicbin.js, rust-recycle.js, rust-read-ahead.js, the packed queries of libreria-tutti.js) against fake bridge handles (tests/rust_loading_node.mjs)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
NODE = shutil.which("node")


@pytest.fixture(scope="module")
def out():
    if not NODE:
        pytest.skip("node not available")
    return json.loads(subprocess.run([NODE, "tests/rust_loading_node.mjs"], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout)


def test_cancel_during_quota_check_does_not_start_the_conversion(out):
    assert out["abortInWindow"]["cancelled"] is True and out["abortInWindow"]["rpc"] == 0


def test_cancel_stops_the_current_worker(out):
    assert out["abortStaleWorker"]["aborted"] == ["w2"]


def test_quota_errors_keep_their_shape_and_other_errors_pass_through(out):
    assert out["quotaJson"]["key"] == "error.quota"
    assert out["plainError"]["name"] == "TypeError"


def test_the_app_converts_without_asking_the_browser_storage(out):
    assert out["quotaApp"]["ok"] is True


def test_xicbin_rejects_a_non_numeric_tolerance(out):
    assert out["tolNaN"] == {"res": None, "rpc": 0}


def test_xicbin_returns_every_buffer_even_when_an_answer_fails(out):
    assert out["failureRecycles"]["res"] is None and out["failureRecycles"]["recycled"] == 2


def test_xicbin_sends_together_and_keeps_the_order(out):
    s = out["success"]
    assert s["order"] == [2, 0, 1] and s["n"] == [0, 2, 1] and s["recycled"] == 3 and s["rust"] == 1 and s["parallel"] == 3


def test_recycler_now_clears_the_timer_and_honours_disabled(out):
    assert out["recycler"] == {"armed": True, "cleared": True, "recycled": 1}


def test_recycler_gives_the_memory_back_when_half_of_the_files_are_gone(out):
    assert out["recyclerFreed"] == {"open": 0, "most": 0, "half": 1, "afterHalf": 1, "again": -1, "small": -1}


def test_the_msn_graph_reads_the_mzml_in_windows(out):
    assert out["graphReads"] == {"mzml": 2, "idx": 100}


def test_read_ahead_gives_the_same_bytes_with_fewer_reads(out):
    a = out["ahead"]
    assert a["mixed"] is True
    assert a["walk"] == {"same": True, "reads": 6}, "one plain read, then windows of 512 bytes"
    assert a["one"] == {"same": True, "reads": 1} and a["far"] == {"same": True, "reads": 3} and a["large"] == {"same": True, "reads": 3}
    assert a["end"]["same"] is True


def test_an_index_is_read_ahead_column_by_column(out):
    x = out["index"]
    assert x["ok"] and x["far"] and x["mixed"] and x["changed"], "the bytes of the plain reader, also after the file changed between two requests"
    assert x["columns"] < 40, "900 short reads of three columns"
    assert x["sparse"] == 10, "reads far apart stay as asked"


def test_identify_all_sends_two_arrays_and_keeps_the_pairs_for_the_exports(out):
    p = out["packed"]
    assert p["queries"] == [{"key": 4, "prec": 200.5}, {"key": 5, "prec": 300.5}, {"key": 6, "prec": 400.5}], "no peaks in the small objects"
    assert (p["mz"], p["it"], p["off"]) == ([50.1, 60.2, 70.3], [3, 0, 9], [0, 2, 2, 3])
    assert p["pairs"] == [[[50.1, 3], [60.2, 0]], [], [[70.3, 9]]]
    assert p["read"] == [[[50.1], [3]], [[], []], [[70.3], [9]]] and p["same"] is True, "the worker drops a peak without intensity, as with the pairs"
