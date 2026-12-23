"""docs/users/stored-data.md lists every item the page keeps in the browser (storage keys, databases, OPFS folders, caches), with reason and duration.
A new item without its line fails here, and so does a line about an item no code names any more."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"
PAGE = (ROOT / "docs" / "users" / "stored-data.md").read_text(encoding="utf-8")
LISTED = set(re.findall(r"`([^`\s]+)`", "\n".join(x for x in PAGE.splitlines() if x.startswith("|"))))
CODE = {p: p.read_text(encoding="utf-8", errors="ignore") for p in WEB.rglob("*.js")
        if not {"vendor", "esempi", "lang"} & set(p.relative_to(WEB).parts) and p.name != "elements.js"}
ALL = "\n".join(CODE.values())


def keys() -> set[str]:
    """The keys of tests/settings_kept.json (test_settings_kept.py keeps that list complete) and those the update notices build from a name."""
    pin = json.loads((ROOT / "tests" / "settings_kept.json").read_text(encoding="utf-8"))["keys"]
    out = {"mzlab-labels" if k == "labels" else "mzlab." + k + ("*" if k.endswith(".") else "") for k in pin}
    updates = "\n".join(t for p, t in CODE.items() if p.name.startswith("aggiorna"))
    out |= {f"mzlab.{k}.last" for k in re.findall(r"""\b(?:due\(|ask\((?="\w+", "))"(\w+)\"""", updates)}
    out |= {f"mzlab.{k}" for k in re.findall(r"""corner\([^\n]*"([\w.]+\.seen)\"""", updates)}
    return {k for k in out if not re.match(r"mzlab\.dev\.\w", k)} | {"mzlab-theme"}      # `mzlab.dev.*` is one line


def databases() -> set[str]:
    named = set(re.findall(r"""\b(?:DB|DB_NAME)\s*=[^;\n]*?"(mzlab[\w-]*)\"""", ALL)) | set(re.findall(r"""indexedDB\.open\("([^"]+)\"""", ALL))
    assert {"mzlab_lab", "mzlab_llm", "mzlab-libs", "mzlab-libdir"} <= named, named
    return named


def folders() -> set[str]:
    """OPFS: the folders of the root and those inside `mzlab/`."""
    inner = set(re.findall(r"""getDirectoryHandle\("mzlab"(?:, \{[^}]*\})?\)\)+\.getDirectoryHandle\("([\w-]+)\"""", ALL))
    inner |= set(re.findall(r"""ARCH\.(?:list|get|put|dir)\("([\w-]+)\"""", ALL)) | set(re.findall(r"""\["mzlab", "(\w+)\"""", ALL))
    root = set(re.findall(r"""root\(\)\)\.getDirectoryHandle\("([\w-]+)\"""", ALL)) | set(re.findall(r"""getDirectory\(\)\)\.getDirectoryHandle\("([\w-]+)\"""", ALL)) - {"mzlab"}
    assert {"files", "idx", "conv", "flow"} <= inner and {"librerie", "normative-imported"} <= root, (inner, root)
    return {"mzlab/" + n for n in inner} | root


def caches() -> set[str]:
    nomi = CODE[WEB / "nomi.js"]
    out = {m + "*" for m in re.findall(r"""CACHE_(?:APP|BIG) = "([^"]+)\"""", nomi)} | set(re.findall(r"""\bCACHE = "([^"]+)\"""", ALL)) | {"mzlab-opz"}
    assert len(out) >= 4, out
    return out


def test_every_stored_item_is_on_the_page():
    missing = sorted((keys() | databases() | folders() | caches()) - LISTED)
    assert not missing, f"stored items without a line in docs/users/stored-data.md (say what it holds, why and for how long): {missing}"


def test_no_line_about_an_item_that_is_gone():
    known = keys() | databases() | folders() | caches() | {"qqq.*"}
    assert not sorted(LISTED - known), f"docs/users/stored-data.md names items no code stores: {sorted(LISTED - known)}"


def test_no_empty_reason_or_duration():
    rows = [[c.strip() for c in x.strip("|").split("|")] for x in PAGE.splitlines() if x.startswith("|") and not x.startswith("|---")]
    assert len(rows) > 30 and all(all(r) for r in rows), [r for r in rows if not all(r)]


def test_the_privacy_page_leads_here():
    assert "(stored-data.md)" in (ROOT / "docs" / "users" / "privacy.md").read_text(encoding="utf-8")
