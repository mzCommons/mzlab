"""The MCP server resolves molecular input from its root using the same rules as the CLI."""
import json
import subprocess

from cargo_util import cli_bin


def call(root, spec):
    params = {"name": "mol_biot", "arguments": {"args": [spec]}}
    line = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params})
    proc = subprocess.run([cli_bin(), "mcp", "--root", root, "--share", "tables"], cwd=root.parent,
                          input=line + "\n", capture_output=True, encoding="utf-8", check=True)
    reply = json.loads(proc.stdout)["result"]
    code = reply["_meta"]["mzlab"]["exit_code"]
    assert reply["isError"] == (code != 0)
    return code, json.loads(reply["content"][0]["text"])


def test_same_named_file_does_not_turn_structure_text_into_a_path(tmp_path):
    cli = subprocess.run([cli_bin(), "mol", "biot", "CCO", "--json"], cwd=tmp_path,
                         capture_output=True, encoding="utf-8", check=True)
    expected = json.loads(cli.stdout)
    assert expected["schema"] == "biot-input/1" and expected["smiles"] == "CCO"
    assert call(tmp_path, "CCO") == (0, expected)
    (tmp_path / "CCO").write_text("{}", encoding="utf-8")
    assert call(tmp_path, "CCO") == (0, expected)
    (tmp_path / "bad.json").write_text("{}", encoding="utf-8")
    code, error = call(tmp_path, "bad.json")
    assert code == 2 and error["error_key"] == "err.mol.draw.needDb"


def test_real_molfile_and_csv_stay_in_the_server_root(tmp_path):
    root = tmp_path / "inputs"
    root.mkdir()
    subprocess.run([cli_bin(), "mol", "draw", "CCC", "--set", "name=Demo", "--out", "demo.mol"],
                   cwd=root, capture_output=True, check=True)
    code, result = call(root, "demo.mol")
    assert code == 0 and result["id"] == "Demo"
    (root / "out.csv").write_text("wrong\n", encoding="utf-8")
    code, error = call(root, "out.csv")
    assert code == 2 and error["error_key"] == "error.biot.columns"
    for filename in ("demo.mol", "out.csv"):
        (root / filename).rename(tmp_path / filename)
        code, error = call(root, "../" + filename)
        assert code == 2 and error["error_key"] == "err.mcp.path.outside"
