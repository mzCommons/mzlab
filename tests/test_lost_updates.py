"""Requests that a worker serves side by side do not undo each other (tests/lost_updates_node.mjs, run by node): the list of the methods keeps every method, and the kept
catalog of the libraries never replaces the one just read from the site."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


@pytest.fixture(scope="module")
def out():
    js = Path(__file__).resolve().parent / "lost_updates_node.mjs"
    return json.loads(subprocess.run(["node", str(js)], check=True, capture_output=True, encoding="utf-8").stdout)


def test_two_reads_of_the_methods_at_once_both_see_all_of_them(out):
    assert out["methods"]["seen"] == [["a.dam", "b.dam"], ["a.dam", "b.dam"]]
    assert out["methods"]["held"] == ["a.dam", "b.dam"]


def test_the_kept_catalog_does_not_replace_the_one_of_the_site(out):
    assert out["catalog"] == {"late": "new", "alone": "old"}
