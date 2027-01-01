#!/usr/bin/env python3
"""Writes docs/licenses/THIRD-PARTY-NOTICES.txt: name, version, licence expression and licence text of every crate compiled into mzLab (site .wasm, desktop app,
CLI), from `cargo metadata` (all targets) and the licence files in each crate. One union file for the three products; each distinct licence file text is written once.

    python3 tools/third_party_notices.py            # write the file (needs the registry sources: cargo fetches them)
    python3 tools/third_party_notices.py --check    # exit 1 when Cargo.lock changed after the file was written (cheap, no network)
    python3 tools/third_party_notices.py --json     # the same list as JSON on stdout (crates + licence groups), nothing written

The code copied into the repository and the WebView2 loader follow (OTHERS), then the npm packages inside the Ketcher bundle, from tools/ketcher-npm.json (written by tools/ketcher_npm.py, which needs the network); --check
also fails when the bundle changed after that list was made, or the list after this file was written.

Exit codes: 0 ok, 1 stale (--check), 4 cargo metadata failed."""
import hashlib, json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
OUT = ROOT / "docs" / "licenses" / "THIRD-PARTY-NOTICES.txt"
LICENSE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|UNLICENSE|NOTICE)", re.I)
MARK = "lock-sha256: "
BEGIN, END = "=== mzlab:crates ===", "=== mzlab:text ==="      # exact lines; crates/mzlab-cli/src/cmd/licenses.rs reads the crate list between them
NPM_BEGIN, NPM_END = "=== mzlab:npm ===", "=== mzlab:npm-text ==="      # the npm packages of Ketcher: other separators, so the CLI's crate list stays crates only
NPM = ROOT / "tools" / "ketcher-npm.json"
NPM_MARK = "ketcher-npm-sha256: "
OTHER = "=== mzlab:other ==="                         # compiled code that is no registry crate, or whose crate leaves out a text: (what it is, file with the text)
OTHERS = (("OpenTFRaw 2.0.0, changed by mzLab (crates/vendor/opentfraw/MODIFICHE-MZLAB.md)", "crates/vendor/opentfraw/LICENSE"),
          ("ruzstd 0.9.1, copy of overlapping matches changed by mzLab (crates/vendor/ruzstd/MZLAB-CHANGES.md)", "crates/vendor/ruzstd/LICENSE"),
          ("sci-form 3.3.0, embedding files changed by mzLab (crates/vendor/sci-form-embed/MZLAB-CHANGES.md)", "crates/vendor/sci-form-embed/LICENSE"),
          ("OpenReadout BAF module, rules written anew in crates/mzlab-lettori/src/brukerbaf/", "crates/mzlab-lettori/src/brukerbaf/LICENSE-OPENREADOUT"),
          ("Microsoft Edge WebView2 loader, inside the crate webview2-com-sys and the Windows app", "docs/licenses/LICENSE-WebView2.txt"))


def npm_digest() -> str:
    return hashlib.sha256(NPM.read_bytes()).hexdigest() if NPM.exists() else "none"


def npm_stale() -> str:
    """Why the Ketcher list is stale ("" when it is current)."""
    if not NPM.exists():
        return "tools/ketcher-npm.json is missing: run python3 tools/ketcher_npm.py"
    import ketcher_npm
    if json.loads(NPM.read_text(encoding="utf-8"))["bundle_sha256"] != ketcher_npm.bundle_digest():
        return "the Ketcher bundle changed after tools/ketcher-npm.json was written: run python3 tools/ketcher_npm.py, then this tool"
    return ""


def render_npm() -> list[str]:
    d = json.loads(NPM.read_text(encoding="utf-8"))
    out = ["", f"npm packages inside Ketcher {d['ketcher']} (mzlab/web/vendor/ketcher/; Ketcher itself: Apache-2.0, LICENSE.txt there): {len(d['packages'])}", ""]
    g: dict[tuple, list[dict]] = {}
    for p in d["packages"]:                           # one group per set of licence files, so each package is named once
        g.setdefault(tuple(p["texts"]), []).append(p)
    for ts, members in sorted(g.items(), key=lambda kv: (kv[1][0]["name"], kv[1][0]["version"], kv[0])):
        out.append(NPM_BEGIN)
        out += [f"{p['name']} {p['version']} ({p['license']})" for p in members]
        out += [NPM_END, "\n\n".join(d["texts"][t] for t in ts) or "(this package ships no licence file: the licence expression above applies)", ""]
    return out


def render_others() -> list[str]:
    out = [""]
    for what, path in OTHERS:
        out += [OTHER, what, "", (ROOT / path).read_text(encoding="utf-8").replace("\r\n", "\n").strip(), ""]
    return out


def lock_digest(text=None):
    """SHA-256 of the registry entries of Cargo.lock (name, version, checksum), so a release bump of the workspace crates does not make the file stale."""
    text = (ROOT / "Cargo.lock").read_text(encoding="utf-8") if text is None else text
    rows = []
    for block in text.split("[[package]]")[1:]:
        if "source = " in block:
            f = dict(re.findall(r'^(name|version|checksum) = "(.*)"$', block, re.M))
            rows.append(f"{f.get('name')} {f.get('version')} {f.get('checksum', '')}")
    return hashlib.sha256("\n".join(sorted(rows)).encode()).hexdigest()


def crates():
    r = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--all-features"], cwd=ROOT, capture_output=True, text=True)
    if r.returncode:
        sys.stderr.write(r.stderr[-2000:])
        sys.exit(4)
    out = []
    for p in json.loads(r.stdout)["packages"]:
        if not p["source"]:
            continue                                  # the workspace crates and vendor/ copies are mzLab's own (MIT) or listed by hand
        d = Path(p["manifest_path"]).parent
        files = sorted(f for f in d.iterdir() if f.is_file() and LICENSE_FILE.match(f.name))
        texts = [f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip() for f in files]
        if not texts and p["name"].startswith("sci-form"):
            # the sci-form layer crates ship no licence file on crates.io: the MIT text kept beside the crate that uses them
            texts = [(ROOT / "crates/mzlab-chem/LICENSE-sci-form").read_text(encoding="utf-8").replace("\r\n", "\n").strip()]
        out.append({"name": p["name"], "version": p["version"], "license": p["license"] or "see crate", "texts": texts})
    for c in out:
        for t in c["texts"]:
            if any(l in (BEGIN, END) for l in t.splitlines()):
                sys.exit(f"{c['name']}: a licence text holds a separator line of the notices file; change BEGIN and END here and in cmd/licenses.rs")
    return sorted(out, key=lambda c: (c["name"], c["version"]))


def groups(cs):
    """Every distinct licence file text once, with the crates that carry it (a file with only its copyright line different is a text of its own)."""
    g = {}
    for c in cs:
        for t in c["texts"] or [""]:
            g.setdefault(t, []).append(c)
    return sorted(g.items(), key=lambda kv: (kv[1][0]["name"], kv[1][0]["version"], kv[0]))


def render(cs):
    head = ["mzLab third-party notices: the Rust crates compiled into the site (.wasm), the desktop app and the CLI.",
            "Generated by tools/third_party_notices.py from Cargo.lock; do not edit. Hand-kept components: THIRD-PARTY-LICENSES.md.",
            f"{MARK}{lock_digest()}", f"{NPM_MARK}{npm_digest()}", f"crates: {len(cs)}", ""]
    for text, members in groups(cs):
        head.append(BEGIN)
        head += [f"{c['name']} {c['version']} ({c['license']})" for c in members]
        head += [END, text or "(this crate ships no licence file: the licence expression above applies)", ""]
    return "\n".join(head + render_others() + render_npm())


def main(a):
    if "--check" in a:
        have = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if f"{MARK}{lock_digest()}\n" not in have or f"{NPM_MARK}{npm_digest()}\n" not in have:
            print("THIRD-PARTY-NOTICES.txt is stale: run python3 tools/third_party_notices.py", file=sys.stderr)
            return 1
        why = npm_stale()
        if why:
            print(why, file=sys.stderr)
            return 1
        return 0
    cs = crates()
    if "--json" in a:
        print(json.dumps({"schema": "licenses/1", "crates": [{k: c[k] for k in ("name", "version", "license")} for c in cs], "lock_sha256": lock_digest()}))
        return 0
    OUT.write_text(render(cs), encoding="utf-8", newline="\n")
    print(f"{OUT.name}: {len(cs)} crates, {OUT.stat().st_size} bytes", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
