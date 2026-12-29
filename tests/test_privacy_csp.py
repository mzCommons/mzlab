"""The privacy page (docs/users/privacy.md) names every network host the site and the desktop app may connect to (connect-src of both CSPs),
and its promise about the assistant matches the policy: the assistant's relay host in a CSP needs the assistant section published."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PRIVACY = ROOT / "docs" / "users" / "privacy.md"
LOCAL = {"'self'", "blob:", "data:", "mzlab:", "ipc:", "http://mzlab.localhost", "http://ipc.localhost"}


def connect_src(text: str) -> list[str]:
    m = re.search(r"connect-src ([^;\"]*)", text)
    assert m, "no connect-src"
    return m.group(1).split()


def hosts() -> dict[str, list[str]]:
    return {f: [h for h in connect_src((ROOT / f).read_text(encoding="utf-8")) if h not in LOCAL]
            for f in ("mzlab/web/index.html", "crates/mzlab-desktop/tauri.conf.json")}


def published(text: str) -> str:
    """The page as readers see it: HTML comments (the text kept for a later switch) removed."""
    return re.sub(r"<!--.*?-->", "", text, flags=re.S)


def check(text: str, by_file: dict[str, list[str]]) -> list[str]:
    page, bad = published(text), []
    for f, hs in by_file.items():
        for h in hs:
            name = re.sub(r"^https?://", "", h).rstrip("/")
            if name not in page:
                bad.append(f"{f}: {h} is not named on the privacy page")
            if "assist" in name and "## The assistant" not in page:
                bad.append(f"{f}: {h} (the assistant relay) is allowed but the assistant section is not published")
        if hs and re.search(r"only connect to its own site", page):
            bad.append(f"{f}: the page says it only connects to its own site, the policy allows {hs}")
    return bad


def test_every_host_named():
    assert check(PRIVACY.read_text(encoding="utf-8"), hosts()) == []


def test_assistant_host_with_old_wording_fails():
    old = "the page can only connect to its own site (the page's security policy enforces this)."
    relay = {"mzlab/web/index.html": ["https://mzlab-assist-proxy.example.workers.dev"]}
    bad = check(old, relay)
    assert any("not named" in b for b in bad) and any("assistant section" in b for b in bad) and any("own site" in b for b in bad)
    page = PRIVACY.read_text(encoding="utf-8")
    assert any("assistant section" in b for b in check(page + "\nmzlab-assist-proxy.example.workers.dev\n", relay)), "the kept section is a comment until switched on"
    on = page.replace("<!-- assistant-on:", "").replace("\n-->", "\n") + "\nmzlab-assist-proxy.example.workers.dev\n"
    assert check(on, relay) == []


def test_kept_assistant_section_matches_the_consent_text():
    page = PRIVACY.read_text(encoding="utf-8")
    assert "<!-- assistant-on:" in page and "## The assistant (only if you turn it on)" in page
    consent = (ROOT / "mzlab" / "web" / "lang" / "en" / "assistant.js").read_text(encoding="utf-8")
    for words in ("relay on Cloudflare", "Anthropic", "does not train", "Raw files never leave your computer", "f1, f2"):
        assert words in consent and words in page, words


def test_terms_of_the_assistant_match_the_switch():
    terms = (ROOT / "docs" / "users" / "assistant-terms.md").read_text(encoding="utf-8")
    index = (ROOT / "docs" / "users" / "README.md").read_text(encoding="utf-8")
    on = any("assist" in h for hs in hosts().values() for h in hs)
    assert ("not switched on yet" in terms) is not on and ("not switched on yet" in index) is not on
    page = PRIVACY.read_text(encoding="utf-8")
    assert "(assistant-terms.md)" in page and "18 or over" in terms and page.count("Federico Cristaudo") == 2
