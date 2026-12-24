"""mzlab/web/rust-bridge.js with a fake Worker: a stale open after a worker death leaves the respawned slot alone; xic/mrm requests overlap."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_bridge_stale_open_and_overlapping_requests():
    r = subprocess.run(["node", str(ROOT / "tests" / "bridge_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_cancel_of_one_conversion_keeps_the_other_requests():
    r = subprocess.run(["node", str(ROOT / "tests" / "lettori_modulo_cancel_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_a_background_on_a_profile_level_reads_the_steps_of_both_files():
    r = subprocess.run(["node", str(ROOT / "tests" / "scans_steps_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_a_worker_that_fails_is_ended_and_its_requests_are_answered():
    r = subprocess.run(["node", str(ROOT / "tests" / "worker_error_end_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_libdlg_stays_open_while_queued_download_runs():
    r = subprocess.run(["node", str(ROOT / "tests" / "libdlg_queued_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]
