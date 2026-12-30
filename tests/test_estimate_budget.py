"""Estimate takes a duration while LLM commands count their budget in integers."""
import json
import re
import shutil
import subprocess
from pathlib import Path

from cargo_util import cli_bin


def read_json(*args, request=None):
    data = None if request is None else json.dumps(request) + "\n"
    p = subprocess.run([cli_bin(), *args], input=data, capture_output=True, encoding="utf-8", check=True)
    return json.loads(p.stdout)


def test_budget_types_match_the_command():
    catalog = {cmd["path"]: flag for group in ("estimate", "llm")
               for cmd in read_json("commands", group, "--json")["commands"]
               for flag in cmd["flags"] if flag["name"] == "--budget"}
    tools = {t["name"]: t["inputSchema"]["properties"]["flags"]["properties"]["budget"]
             for t in read_json("mcp", "--list-tools", "--json")["tools"]
             if t["name"] in ("estimate", "llm_context", "llm_params", "llm_inspect")}
    for name in ("llm context", "llm params", "llm inspect"):
        assert catalog[name]["type"] == "int"
        assert tools[name.replace(" ", "_")]["type"] == "integer"

    flag, prop = catalog["estimate"], tools["estimate"]
    assert flag["type"] == prop["type"] == "string"
    assert flag["help"] == prop["description"]
    for example in ("90s", "20m", "2h"):
        assert example in flag["help"]
    for valid in ("90s", "20m", "2h", "0.01s", ".5m", "1e2s"):
        assert re.fullmatch(prop["pattern"], valid)
    for invalid in ("90", "0s", "-1m", "2x", "2µ"):
        assert not re.fullmatch(prop["pattern"], invalid)


def test_estimate_accepts_the_advertised_budget(tmp_path):
    source = sorted((Path(__file__).parent / "data/groups").rglob("*.mzML"))[0]
    sample = shutil.copyfile(source, tmp_path / "x.mzML")
    result = read_json("estimate", sample, "--optimize", "--budget", "90s", "--json")
    assert result["schema"] == "estimate-opt/1" and result["done"] == result["planned"]
    args = {"args": [sample.name], "flags": {"optimize": True, "budget": "90s"}}
    request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "estimate", "arguments": args}}
    reply = read_json("mcp", "--root", tmp_path, "--share", "tables", request=request)["result"]
    assert not reply["isError"] and reply["_meta"]["mzlab"]["exit_code"] == 0
