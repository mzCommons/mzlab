"""Exercise all twelve Flow report nodes through the CLI and the MCP table tool.

Run with --cli PATH. Transport parity cannot establish numerical correctness.
A missing payload stays pending, even for a node that reports itself ready.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from check_flow_report_engines import (
    IDS, emerging, fingerprint, fixture, follow_up, paired, request,
)

CASES = ("complete", "one", "singleton", "missing", "constant", "duplicate", "unknown", "bad_id", "large")
EXPECTED_ERRORS = {
    "duplicate": ("err.flow.report.duplicateFile", {"file": "run-2"}),
    "unknown": ("err.flow.report.setting", {
        "report": "blank", "setting": "unknown_option", "valid": "sources, blank_types, statistic",
    }),
    "bad_id": ("err.flow.report.unknown", {"report": "xyz"}),
}
ERROR_KEYS = {"schema", "code", "error_key", "params", "message", "hint", "command"}


def example(case):
    files = fixture(2, False, False)
    if case == "complete":
        files = files[:4]
        for i, f in enumerate(files):
            f["sample"]["group"] = "before" if i % 2 == 0 else "after"
            f["sample"]["extra"]["pair"] = f"pair{i // 2}"
        files.reverse()
    if case in ("one", "large"):
        files = files[:1]
    for i, f in enumerate(files):
        if case == "singleton":
            f["sample"]["group"] = "alone" if i == 1 else "others"
        if case == "constant":
            f["x"] = f["y"] = 5
    if case == "duplicate":
        files[0]["sample"]["file"] = files[1]["sample"]["file"]
    data = request(files, False)
    reports = data["reports"]
    for name in IDS:
        reports.setdefault(name, {})
    if case == "unknown":
        reports["blank"]["unknown_option"] = True
    if case == "complete":
        reports["emerging"]["sources"] = dict(history="synthetic")
    if case == "bad_id":
        reports["xyz"] = {}
    if case == "missing":
        data["quantities"] = {}
        for m in data["attrib"]["measures"]:
            for cell in m["cells"]:
                cell.update(state="absent", area=None)
    if case == "large":
        t = data["attrib"]
        for i in range(3, 10001):
            t["rows"].append(dict(t["rows"][0], id=i, row_uid=f"row{i}"))
            t["measures"].append(dict(t["measures"][0], id=i))
    return data


def invoke(cli, root, case):
    path = root / "input.json"
    path.write_text(json.dumps(example(case)), encoding="utf-8")
    command = [cli, "flow", "report", "--inputs", path.name]
    args = dict(cwd=root, capture_output=True, timeout=180)
    raw = subprocess.run(command, **args)
    result = subprocess.run(command + ["--json"], **args)
    call = dict(name="flow_report", arguments=dict(args=[path.name], flags=dict(inputs=True)))
    rpc = dict(jsonrpc="2.0", id=1, method="tools/call", params=call)
    server = subprocess.run([cli, "mcp", "--root", root, "--share", "tables"],
                            input=(json.dumps(rpc) + "\n").encode(), check=True, **args)
    answer = json.loads(server.stdout)["result"]
    return raw, result, answer


def check(cli, root, case):
    raw, result, answer = invoke(cli, root, case)
    expected = 2 if case in EXPECTED_ERRORS else 0
    if raw.returncode != expected or result.returncode != expected or raw.stdout != result.stdout:
        raise ValueError(f"CLI exits {raw.returncode}, {result.returncode} or --json mismatch")
    if answer["isError"] != bool(expected):
        raise ValueError("MCP error flag")
    text = answer["content"][0]["text"].encode()
    obj = json.loads(raw.stdout)
    reply = json.loads(text)
    if reply.get("digest") is True:
        digest = (obj["schema"], len(raw.stdout), hashlib.sha256(raw.stdout).hexdigest())
        if digest != (reply["of"], reply["bytes"], reply["sha256"]):
            raise ValueError("MCP digest")
    elif raw.stdout.removesuffix(b"\n") != text:
        raise ValueError("MCP response differs")
    if expected:
        if not ERROR_KEYS <= obj.keys() or obj["schema"] != "error/1" or obj["code"] != expected:
            raise ValueError("error/1 envelope")
        if (obj["error_key"], obj["params"]) != EXPECTED_ERRORS[case]:
            raise ValueError(f"wrong diagnostic for {case}: {obj['error_key']} {obj['params']}")
        if not obj["hint"]:
            raise ValueError(f"missing hint for {case}")
        print(case, expected, obj["error_key"], obj["message"])
        return set()
    if obj["schema"] != "flow-reports/1" or set(obj) != {"schema", "registry", "inputs", "nodes"}:
        raise ValueError("report envelope")
    if sorted(n["id"] for n in obj["nodes"]) != sorted(IDS):
        raise ValueError("missing or duplicate report")
    if case == "complete":
        for node in obj["nodes"]:
            if node["id"] in ("paired", "emerging", "fingerprint", "follow_up") and node["missing"]:
                raise ValueError(f"{node['id']} unexpectedly missing {node['missing']}")
    pending = set()
    for node in obj["nodes"]:
        name = node["id"]
        reason = node.get("reason") or node.get("missing")
        if node["status"] in ("failed", "partial") and not reason:
            raise ValueError(f"{name} missing explanation")
        if node.get("payload") is None:
            pending.add(name)
        print(case, name, node["status"], reason, "pending" if name in pending else "payload")
    return pending


def reference_checks():
    """Hand-worked controls for the four references, independent of engine availability."""
    cases = [
        (paired({"a": 0, "b": 4, "c": None, "d": 3}, {"c": 5, "b": 2, "a": 2}),
         dict(n=2, unpaired=1, mean_difference=0, ratios=[None, 0.5])),
        (paired({"a": 1}, {"b": 1}), dict(n=0, unpaired=2, mean_difference=None, ratios=[])),
        (fingerprint({"x": 2, "y": 4}, {"y": 8, "x": 5}), 5),
        (fingerprint({"x": 2}, {"x": 2}), 0),
        (fingerprint({"x": 2}, {"y": 2}), None),
        (fingerprint({"x": None}, {"x": 2}), None),
        (emerging([None, False, True, True]), dict(first=2, recurrence=1, new=False)),
        (emerging([False, True, False, True]), dict(first=1, recurrence=1, new=True)),
        (emerging([True]), dict(first=0, recurrence=0, new=False)),
        (emerging([]), dict(first=None, recurrence=0, new=False)),
        (follow_up([("blank", ["a", "a", "b"], True), ("repeat", ["c"], False)], {"b"}),
         {"blank": 1}),
        (follow_up([("qc", ["x"], True), ("repeat", ["x"], True)], {"x"}),
         {"qc": 0, "repeat": 0}),
    ]
    for actual, expected in cases:
        if actual != expected:
            raise ValueError(f"reference mismatch: {actual!r} != {expected!r}")
    print(len(cases), "reference controls (not engine comparisons)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--allow-pending", action="store_true")
    args = parser.parse_args()
    reference_checks()
    errors = 0
    pending = set()
    for case in CASES:
        with tempfile.TemporaryDirectory() as root:
            try:
                pending.update(check(args.cli.resolve(), Path(root), case))
            except (KeyError, ValueError, TypeError, IndexError, subprocess.SubprocessError) as exc:
                errors += 1
                print(case, "FAIL", exc)
    print(len(CASES), "cases,", errors, "transport differences. Pending:", sorted(pending))
    return int(bool(errors or (pending and not args.allow_pending)))


if __name__ == "__main__":
    raise SystemExit(main())
