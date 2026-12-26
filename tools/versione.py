"""One version for the site and the desktop app: Cargo.toml, tauri.conf.json, CITATION.cff (and .zenodo.json if it has one) must agree.

    python3 tools/versione.py                  # all the files say the same version
    python3 tools/versione.py --tag v0.2.0     # ... and it is the one of the tag
    python3 tools/versione.py --tag v0.2.0 also runs the release gate (tools/gate_release.py); there is no way to skip it
    python3 tools/versione.py --note v0.2.0    # prints the notes of that version: docs/release/NOTES-v0.2.0.md if it exists, else the entries of
                                              # its section of CHANGELOG.md marked «Check again:» or «Known problem:» (nothing if none is; fails without the section)
Stdlib only. Used by tests/test_versione.py (required pytest job) and by .github/workflows/release.yml."""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^\d+\.\d+\.\d+$")
MAX_NOTE = 120_000  # GitHub refuses a release text over 125,000 characters, and the release adds about 3,500 of its own


def versioni(root: Path = ROOT) -> dict[str, str]:
    out: dict[str, str] = {}
    cargo = (root / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r"\[workspace\.package\][^\[]*?^version\s*=\s*\"([^\"]+)\"", cargo, re.M | re.S)
    if m:
        out["Cargo.toml"] = m.group(1)
    tauri = json.loads((root / "crates/mzlab-desktop/tauri.conf.json").read_text(encoding="utf-8"))
    out["crates/mzlab-desktop/tauri.conf.json"] = str(tauri.get("version", ""))
    m = re.search(r"^version:\s*\"?([^\"\s#]+)\"?", (root / "CITATION.cff").read_text(encoding="utf-8"), re.M)
    if m:
        out["CITATION.cff"] = m.group(1)
    zen = json.loads((root / ".zenodo.json").read_text(encoding="utf-8"))
    if "version" in zen:
        out[".zenodo.json"] = str(zen["version"])
    return out


def controlla(root: Path = ROOT, tag: str | None = None) -> list[str]:
    """Problems found (empty list = fine)."""
    v = versioni(root)
    errors = [f"{f}: no version found" for f in ("Cargo.toml", "crates/mzlab-desktop/tauri.conf.json", "CITATION.cff") if not v.get(f)]
    for f, x in v.items():
        if x and not SEMVER.match(x):
            errors.append(f"{f}: '{x}' is not X.Y.Z")
    if len({x for x in v.values() if x}) > 1:
        errors.append("the versions differ: " + ", ".join(f"{f}={x}" for f, x in v.items()))
    if tag is not None:
        want = tag[1:] if tag.startswith("v") else tag
        bad = [f for f, x in v.items() if x != want]
        if bad:
            errors.append(f"tag {tag}: these files do not say {want}: {', '.join(bad)}")
    return errors


MARKS = {"Check again": "**Check these results again:**", "Known problem": "**Known problems:**"}


def short_notes(section: str) -> str:
    """What the page of a release says of its section of CHANGELOG.md: the entries that start with a mark of MARKS, in bold or not. The others are behind its link."""
    entries = [" ".join(e.split()) for e in re.findall(r"^- (.*(?:\n[ \t]+\S.*)*)", section, re.M)]
    found = {k: [m[1] for e in entries if (m := re.match(rf"(?:\*\*)?{k}:(?:\*\*)?\s*(.+)", e))] for k in MARKS}
    return "\n\n".join(f"{MARKS[k]}\n" + "\n".join(f"- {x[0].upper()}{x[1:]}" for x in v) for k, v in found.items() if v)


def nota(versione: str, root: Path = ROOT) -> str:
    """The text for users of docs/release/NOTES-vX.Y.Z.md, else the marked entries of the section '## [X.Y.Z]' of CHANGELOG.md (short_notes)."""
    v = versione[1:] if versione.startswith("v") else versione
    text = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    m = re.search(rf"^## \[{re.escape(v)}\][^\n]*\n(.*?)(?=^## \[|^\[[^\]]+\]:\s|\Z)", text, re.M | re.S)
    body = m.group(1).strip() if m else ""
    if not body:
        raise SystemExit(f"CHANGELOG.md has no notes for {v}: write the section '## [{v}] - AAAA-MM-GG' before the tag")
    short = root / "docs" / "release" / f"NOTES-v{v}.md"
    body = short.read_text(encoding="utf-8").strip() if short.is_file() else short_notes(body)
    if len(body) > MAX_NOTE:  # checked in the first job: a release refused at the last step wastes every build
        raise SystemExit(f"the notes of {v} have {len(body)} characters, the limit is {MAX_NOTE}: write a short text for users in docs/release/{short.name}")
    return body + "\n" if body else ""


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--tag", help="tag of the release (vX.Y.Z): every file must say that version")
    ap.add_argument("--note", metavar="VERSIONE", help="print the notes of that version from CHANGELOG.md")
    a = ap.parse_args(argv)
    if a.note:
        sys.stdout.write(nota(a.note))
        return 0
    errors = controlla(tag=a.tag)
    for e in errors:
        print("ERROR", e, file=sys.stderr)
    if a.tag and not errors:
        import gate_release

        if gate_release.run(ROOT, a.tag.lstrip("v"), out=lambda m: print(m, file=sys.stderr)):
            errors.append("release gate failed: fix the FAIL lines above (docs/agenti/release.md)")
            print("ERROR", errors[-1], file=sys.stderr)
    if not errors:
        print("version", next(iter(versioni().values())))
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
