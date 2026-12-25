"""The anonymous public proxy of the assistant (mzlab/proxy/, docs/agenti/assistant-proxy.md): builds the `llm` .wasm once and runs `node --test mzlab/proxy/test/`
(gates, closed body, ledger caps, settlement, rollover, no key in any output, no logging, CPU per request). Skipped without node, cargo, the wasm32 target
or wasm-bindgen outside CI; in CI a missing tool or a failed build fails."""
import os
import subprocess
from pathlib import Path

import pytest
from cargo_util import CI, installed, run, tools_missing

ROOT = Path(__file__).resolve().parent.parent


@pytest.fixture(scope="module")
def wasm_dir(tmp_path_factory):
    missing = tools_missing()
    if missing and not CI:
        pytest.skip(f"{', '.join(missing)} not available (the ledger of the proxy is Rust)")
    out = tmp_path_factory.mktemp("proxy-wasm")
    for cmd in (None if installed("--target", "wasm32-unknown-unknown", "-p", "mzlab-llm-wasm") else ["cargo", "build", "--release", "--locked", "--target", "wasm32-unknown-unknown", "-p", "mzlab-llm-wasm"],
                ["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(out), "target/wasm32-unknown-unknown/release/mzlab_llm_wasm.wasm"]):
        if cmd:
            run(*cmd)   # a failed build raises: it is a failure, never a skip
    return out


def test_proxy_node_suite(wasm_dir):
    env = {**os.environ, "MZLAB_LLM_WASM_DIR": str(wasm_dir)}
    p = subprocess.run(["node", "--test", "--test-reporter=tap", "mzlab/proxy/test/"], cwd=ROOT, env=env, capture_output=True, text=True, timeout=600)
    out = p.stdout + p.stderr
    assert p.returncode == 0, out[-4000:]
    assert "# fail 0" in out and "# skipped 0" in out, out[-4000:]
    cpu = [line for line in out.splitlines() if "proxy CPU per request" in line]
    assert cpu, out[-2000:]
    print(cpu[0])


def test_no_key_shaped_literal_in_the_proxy():
    for f in (ROOT / "mzlab/proxy").rglob("*"):
        if f.is_file() and not {"wasm", "node_modules", ".wrangler"} & set(f.relative_to(ROOT / "mzlab/proxy").parts):
            assert "sk-ant" not in f.read_text(encoding="utf-8", errors="replace"), f
