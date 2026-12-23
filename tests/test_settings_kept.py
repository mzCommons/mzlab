"""Every storage key the page code names is classified in tests/settings_kept.json, so a new setting cannot be added without a place to be kept.
A key that is gone from the code must leave the list too. Settings are remembered by themselves (owner, 9 Dec 2026): the only keys that ask are `work`."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PIN = json.loads((ROOT / "tests" / "settings_kept.json").read_text(encoding="utf-8"))["keys"]
NAMED = re.compile(r"""NOMI\.(?:KEY|get|set|remove)\(\s*["'`]([^"'`]+)["'`]""")
LITERAL = re.compile(r"""(?:get|set|remove)Item\(\s*["'`](?:mzlab|qqq)\.([^"'`]+)["'`]""")
# A key kept in a constant or built from a prefix ("mzlab.pal.pins", "mzlab.combo.") is named only as a plain string.
PLAIN = re.compile(r"""["'`](?:mzlab|qqq)\.([A-Za-z0-9_.]+)["'`$]""")
NOT_KEYS = {"lang"}       # the language of old versions: the migration names it only to leave it alone
KINDS = {"setting", "seen", "work", "run", "admin", "dev"}


def code_keys():
    found = set()
    for top in ("mzlab/web", "TP_Mine"):
        for p in (ROOT / top).rglob("*.js"):
            if "vendor" in p.parts or "esempi" in p.parts or p.name == "elements.js":
                continue
            t = p.read_text(encoding="utf-8", errors="ignore")
            found |= {m.group(1) for m in NAMED.finditer(t)} | {m.group(1) for m in LITERAL.finditer(t)}
            if "lang" not in p.parts:
                code = "\n".join(x for x in t.splitlines() if not x.lstrip().startswith(("//", "*", "/*")))
                found |= {m.group(1) for m in PLAIN.finditer(code)}
    return found - NOT_KEYS


def test_every_key_has_a_kind():
    assert set(PIN.values()) <= KINDS, set(PIN.values()) - KINDS


def test_no_unlisted_key_in_the_code():
    new = sorted(code_keys() - set(PIN))
    assert not new, f"storage keys not in tests/settings_kept.json (add each with its kind): {new}"


def test_no_listed_key_missing_from_the_code():
    gone = sorted(set(PIN) - code_keys())
    assert not gone, f"keys of tests/settings_kept.json no page code names any more: {gone}"
