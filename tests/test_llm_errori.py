"""The errors that stop the assistant have a plain text in the catalog and on the Flow panel (never the raw key)."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import lang_catalog  # noqa: E402
# keys that can end a turn or a send; Rust emits them, the page must say them in words
TERMINAL = ["auth", "rate", "context", "network", "bad_response", "aborted", "provider", "module", "limit.workspace", "limit.spend",
            "limit.calls", "plan.tries", "profile.course", "level.denied", "context.budget", "consent", "key.missing",
            "proxy.closed", "proxy.off", "proxy.budget", "proxy.body", "proxy.origin", "proxy.region"]


def test_catalogs_and_flow_panel_have_every_terminal_error():
    en = lang_catalog.testo("en")
    flow = (ROOT / "flow/lazy/flow-llm-errors.js").read_text(encoding="utf-8")
    for k in TERMINAL:
        key = f'"err.llm.{k}"'
        assert key in en, f"lang/en misses {key}"
        assert key in flow, f"flow-llm-errors.js misses {key}"


def test_errors_module_is_loaded_with_the_assistant():
    # the errors come with the facts card, and the assistant loads only after that promise
    shell = (ROOT / "flow/lazy/flow-shell.js").read_text(encoding="utf-8")
    m = re.search(r'const facts = L\.load\("flow-llm-errors\.js"', shell)
    assert m, "flow-llm-errors.js is not loaded with the facts"
    assert re.search(r'facts\.then\(\(\) => L\.load\([^)]*"flow-llm\.js"\)', shell[m.end():]), "the assistant does not wait for the errors"


def test_the_spend_limit_names_its_limit():
    # the proxy and the page give `limit` (session, ip, rate, tokens): the catalog shows it
    m = re.search(r'"err\.llm\.limit\.spend":\s*"([^"]*)"', lang_catalog.testo("en"))
    assert m and "{limit}" in m.group(1)
    assert "q.limit" in (ROOT / "flow/lazy/flow-llm-errors.js").read_text(encoding="utf-8")
