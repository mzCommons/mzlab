"""Full report parity. Build the CLI, flowtab and flowreports from the same checkout.

Set MZLAB_PARITY_CLI to the CLI path and MZLAB_PARITY_WASM to the wasm-feat
directory. MZLAB_CHROMIUM can select a local Chromium executable.
"""
import json
import os
from pathlib import Path
import subprocess

import pytest


def request_for(audit, partial):
    files = audit.fixture(None if partial else 2, False, False)
    for i, file in enumerate(files):
        file["sample"]["group"] = "before" if i % 2 == 0 else "after"
        file["sample"]["extra"]["pair"] = str(i // 2)
    data = audit.request(files, False)
    reports = data["reports"]
    reports.update(audit.paired_case(False, True)["reports"])
    reports.update(audit.plan_case(False, False)["reports"])
    reports.update(audit.history_case([1, 2, 3], False, None)["reports"])
    reports["emerging"]["campaigns"] = ["old", "new"]
    for mapping in reports["emerging"]["mappings"]:
        mapping.pop("campaign", None)
    reports["fingerprint"] = {}
    if partial:
        data["attrib"]["measures"][1]["cells"][2] = dict(state="detected", area=None)
    return json.dumps(data)


def test_full_and_partial_reports(tmp_path, monkeypatch):
    if not os.getenv("MZLAB_PARITY_CLI") and not os.getenv("MZLAB_PARITY_WASM"):
        pytest.skip("needs CLI and both Flow WASM modules")
    root = Path(__file__).resolve().parents[1]
    monkeypatch.syspath_prepend(str(root / "tools"))
    import check_flow_report_engines as audit
    import parity_flow_reports as parity

    cli = Path(os.environ["MZLAB_PARITY_CLI"]).resolve()
    wasm = Path(os.environ["MZLAB_PARITY_WASM"]).resolve()
    requests, expected = [], []
    for case in ("ready", "partial"):
        folder = tmp_path / case
        folder.mkdir()
        data = request_for(audit, case == "partial")
        answer = parity.native(cli, folder, data)
        nodes = json.loads(answer)["nodes"]
        assert [node["id"] for node in nodes] == parity.IDS
        for node in nodes:
            assert node["status"] == case and node.get("payload") is not None, node["id"]
        (tmp_path / f"{case}.input").write_bytes(data.encode())
        (tmp_path / f"{case}.output").write_bytes(answer.encode())
        requests.append(data)
        expected.append(answer)
    parity.browser(wasm / "flowtab", os.getenv("MZLAB_CHROMIUM"), requests, expected, wasm / "flowreports")
    parity.follow_list(cli, wasm / "flowreports", os.getenv("MZLAB_CHROMIUM"))
    for count in ("1", "4"):
        subprocess.run(
            ["cargo", "test", "--locked", "-p", "mzlab-desktop", "--test", "parity_flow_reports"],
            cwd=root, env=dict(os.environ, FLOW_PARITY=str(tmp_path), RAYON_NUM_THREADS=count), check=True,
        )
