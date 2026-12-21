"""A failed notebook write must retain edits and deletions through retry and reload."""
import subprocess
from pathlib import Path


def test_notebook_retry():
    subprocess.run(["node", str(Path(__file__).with_name("nb_retry_node.cjs"))], check=True, timeout=15)
