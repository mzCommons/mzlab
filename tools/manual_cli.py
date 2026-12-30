"""Writes the command reference of the public manual: docs/manual/cli/reference.md and one ref-<family>.md per command family, from `mzlab-cli commands --json`.
`python3 tools/manual_cli.py` rewrites the pages, `--check` only tells whether they are current (exit 1 if not). The binary is `$MZLAB_CLI`, else `cargo run -p mzlab-cli`.
The hidden Flow commands (`flow`, `llm`) and `help-md` are left out."""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "manual" / "cli"
HIDDEN = {"flow", "llm", "help-md"}
# One line per family: what the commands of the family are for (the only hand-written text of the generated pages).
FAMILIES = {
    "file": "Open, describe, convert and check files.",
    "trace": "Chromatograms, extracted ion chromatograms and background traces.",
    "dad": "UV (diode array) data: spectra, traces and their link to the MS.",
    "spectrum": "Single spectra, their comparison and export.",
    "lib": "Spectral libraries: which packages to download for your files, and a lookup across installed libraries.",
    "peak": "Peak detection, limits, areas and signal-to-noise.",
    "raw": "Questions about high-resolution raw data: masses, isotopes, windows.",
    "ion": "Masses, isotope patterns and formulas.",
    "search": "What a typed text is compatible with, as the search box answers it.",
    "ms2": "Formulas of the peaks of an MS2 spectrum and the losses against a reference.",
    "msn": "MSn fragmentation graphs, the MSn library and fragmentation rules.",
    "mol": "Structures: labels, checks, drawings and searches.",
    "method": "An acquisition method against a data file.",
    "layout": "A saved arrangement of the Data panels.",
    "sample": "Sample names, roles, groups and designs.",
    "features": "The non-targeted feature table of a series of files.",
    "table": "Work on feature tables.",
    "study": "Several analyses of the same study joined by sample.",
    "quant": "Target lists integrated over a series of files.",
    "estimate": "Detection parameters estimated from the data.",
    "campaign": "Decisions saved for a measurement campaign.",
    "db": "Reference lists and in-silico candidates.",
    "sirius": "Spectra handed to the SIRIUS that is open on this computer.",
    "completions": "Shell completion scripts.",
    "commands": "The list of every command, for people and for AI agents.",
    "schema": "The JSON Schema of every output document.",
    "mcp": "Serves the commands to AI assistants.",
    "serve": "The mzLab site on this computer, for a browser that cannot open it from a file.",
    "licenses": "The licenses of the libraries mzLab is built with.",
    "report": "An anonymous error report to paste into a bug report; sends nothing.",
}


# commands that exit 3 on a partial read (crates/mzlab-cli/src/partial_read.rs, PARTIAL)
PARTIAL_READ = {"file info", "trace chrom", "trace xic", "spectrum get", "spectrum list", "lib default", "peak qc"}

def catalogue(path: list[str]) -> dict:
    cli = [os.environ["MZLAB_CLI"]] if os.environ.get("MZLAB_CLI") else ["cargo", "run", "-q", "-p", "mzlab-cli", "--locked", "--"]
    r = subprocess.run(cli + ["commands", "--json"] + path, cwd=ROOT, capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr[-1500:])
    return json.loads(r.stdout)


def cap(s: str) -> str:
    return s[:1].upper() + s[1:]


def cell(s: str) -> str:
    return s.replace("|", "\\|")


def stdout_text(o: dict | None) -> str:
    if not o:
        return "Nothing on stdout, or JSON with `--json`."
    fmt, schema = o.get("format"), o.get("schema")
    if schema and fmt:
        return f"{'JSON' if fmt == 'json' else fmt.upper() if fmt == 'csv' else cap(fmt)}, schema `{schema}`."
    if schema:
        return f"JSON, schema `{schema}`." if "/" in schema else f"{schema}."
    if fmt:
        txt = "JSON" if fmt == "json" else cap(fmt)
        return f"{txt}." + (" With `--json`: JSON." if o.get("json_flag") and fmt != "json" else "")
    return "JSON with `--json`." if o.get("json_flag") else "Text."


def command_md(c: dict, meaning: dict, known: set[str]) -> str:
    out = [f"## `{c['path']}`", "", cap(c["summary"]).rstrip(".") + "." if c["summary"] else "", ""]
    out += ["```", "mzlab-cli " + c["synopsis"], "```", ""]
    if c.get("args"):
        out += ["| Argument | Kind | Required |", "|---|---|---|"]
        for a in c["args"]:
            name = a["name"] + ("..." if a.get("repeat") else "")
            out.append(f"| `{cell(name)}` | {a.get('kind', '')} | {'yes' if a.get('required') else 'no'} |")
        out.append("")
    flags = [f for f in c.get("flags", []) if f["name"] != "--json"]
    if flags:
        out += ["| Flag | Type | Meaning |", "|---|---|---|"]
        for f in flags:
            typ = "|".join(f["enum"]) if f.get("enum") else f.get("type", "")
            meaning_txt = f.get("help", "") + (f" (default {f['default']})" if "default" in f else "")
            out.append(f"| `{f['name']}` | {cell(typ)} | {cell(meaning_txt)} |")
        out.append("")
    output = stdout_text(c.get("stdout"))
    if c["path"] == "quant carryover":
        output = "CSV by default. `--json` returns `carryover/1`. `--dry-run` returns `carryover-plan/1`."
    out += [f"Output: {output}", ""]
    if c.get("exit_codes"):
        out += ["Exit codes: " + ", ".join(f"{k} ({meaning[str(k)]})" for k in c["exit_codes"]) + ".", ""]
        if c["path"] in PARTIAL_READ and 3 in c["exit_codes"]:
            out += ["Exit 3 also means a file was read only in part: the answer is still whole (on stdout, or in the file given to `--out`, with the warning on stderr).", ""]
    if c.get("see_also"):
        names = [f"[`{s}`](#{s.replace(' ', '-')})" if s in known else f"`{s}`" for s in c["see_also"]]
        out += ["See also: " + ", ".join(names) + ".", ""]
    return "\n".join(out)


def pages() -> dict[str, str]:
    top = catalogue([])
    order: list[str] = []
    for c in top["commands"]:
        fam = c["synopsis"].split()[0]
        if fam not in HIDDEN and fam not in order:
            order.append(fam)
    result: dict[str, str] = {}
    rows = []
    for fam in order:
        cmds = catalogue([fam])["commands"]
        meaning = top["exit_code_meaning"]
        same = {c["path"] for c in cmds}
        body = f"# `{fam}`: command reference\n\n{FAMILIES[fam]}\n\nGenerated from `mzlab-cli commands --json {fam}`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.\n\n"
        body += "\n".join(command_md(c, meaning, same) for c in cmds)
        result[f"ref-{fam}.md"] = body
        rows.append(f"| [`{fam}`](ref-{fam}.md) | {len(cmds)} | {FAMILIES[fam]} |")
    meaning = top["exit_code_meaning"]
    head = "# Command reference\n\nOne page per command family, generated from the command table of `mzlab-cli`, so it matches the program you run. `mzlab-cli commands --json` prints the same table for scripts.\n\n"
    head += "## Options of every command\n\n| Flag | Type | Meaning |\n|---|---|---|\n"
    head += "\n".join(f"| `{g['name']}` | {g['type']} | {cell(g['help'])} |" for g in top["global_flags"]) + "\n\n"
    head += "## Exit codes\n\n| Code | Meaning |\n|---|---|\n" + "\n".join(f"| {k} | {v} |" for k, v in meaning.items()) + "\n\n"
    head += "## Families\n\n| Family | Commands | What for |\n|---|---|---|\n" + "\n".join(rows) + "\n"
    result["reference.md"] = head
    return result


def main(argv: list[str]) -> int:
    new = pages()
    stale = [n for n, t in new.items() if not (OUT / n).exists() or (OUT / n).read_text(encoding="utf-8") != t]
    stale += [p.name for p in OUT.glob("ref-*.md") if p.name not in new]
    if not stale:
        return 0
    if "--check" in argv:
        print(f"{', '.join(sorted(stale))}: generated pages are stale: run python3 tools/manual_cli.py")
        return 1
    for p in OUT.glob("ref-*.md"):
        if p.name not in new:
            p.unlink()
    for n, t in new.items():
        (OUT / n).write_text(t, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
