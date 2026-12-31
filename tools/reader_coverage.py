#!/usr/bin/env python3
"""Reader coverage: what the vendor readers do on every public file of the private corpus, and with what proof.

    python3 tools/reader_coverage.py sweep  [--cli PATH] [--work DIR] [--second]   # open and convert every input
    python3 tools/reader_coverage.py references [--cli PATH] [--work DIR]          # compare with the msconvert tree
    python3 tools/reader_coverage.py table  [--work DIR] [--write]                 # docs/reader-coverage.md
    python3 tools/reader_coverage.py matrix [--write]                              # its maker x experiment table, from its own rows

`sweep` runs `mzlab-cli file info` and `file convert` on each input of `dati/formati` (zip archives are extracted in the
work folder, nothing is written in the data repository) and keeps one JSON line per input. `--second` also converts each
input with the OpenMassSpec readers (a helper crate built in the work folder, never part of the workspace) and compares
the two mzML files. `references` compares every input that has an msconvert mzML in the data repository
(`tools/reference_tree.py`). `table` joins the sweep, the references, the second reader and `external_reference.py --json`
into the public table:
dataset accessions and outcomes only, no value read from the data. Without the data repository: «SKIPPED: no data», exit 0.
Standard library only; a dev tool, not part of the program."""
import argparse
import collections
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_percorsi  # noqa: E402
import external_reference as er  # noqa: E402
import reference_tree  # noqa: E402

TABLE = ROOT / "docs" / "reader-coverage.md"
FILE_EXT = (".wiff", ".wiff2", ".raw", ".lcd", ".qgd", ".lcdx", ".cdf", ".baf", ".yep", ".uimf", ".mbi", ".peg", ".smp", ".uep", ".h5", ".iarc", ".t2d", ".xms", ".sms", ".jpf", ".jsp", ".jdx", ".itm", ".ita", ".itmx", ".itax", ".epos", ".pos", ".rhit", ".mcd", ".im", ".sac", ".icp", ".datx", ".op", ".jcamp", ".spc", ".gaml", ".animl", ".mea", ".qmp", ".ffc", ".mzdb", ".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt", ".run", ".gcd", ".unt", ".u2", ".arw", ".cmbx", ".prm", ".dat", ".asc", ".res", ".result", ".dxf", ".cf", ".did", ".caf", ".scn", ".ch", ".uv", ".dx")
DIR_EXT = (".d", ".raw")
# Keys of a refusal the program states for a format or instrument it does not read.
UNSUPPORTED = {"err.file.wiffScanType", "err.file.wiffNeeds2", "err.file.notAccepted", "err.file.wiffNoScan",
               "err.file.brukerFtms", "err.file.brukerFlex", "err.file.shimadzu"}
# Keys that say the input itself is not whole (a cut download, an unfinished acquisition, a folder without its data).
NOT_WHOLE = {"err.file.rawTruncated", "err.file.rawUnfinished", "err.file.functionsEmpty", "err.file.agilentNoPeaks",
             "err.file.brukerNoBin", "err.file.brukerCalibration"}
SECOND_TOML = '[package]\nname = "second"\nversion = "0.0.0"\nedition = "2021"\n[dependencies]\n' \
              'openmassspec-io = { version = "3.0.0", features = ["all"] }\n'
SECOND_MAIN = """use std::path::Path;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let Some(det) = openmassspec_io::detect_format(Path::new(&a[1])) else { eprintln!("undetected"); std::process::exit(4) };
    match openmassspec_io::convert_to_mzml(&det, Path::new(&a[2]), &openmassspec_io::ConvertOptions::new()) {
        Ok(_) => eprintln!("ok"),
        Err(e) => { eprintln!("error: {e}"); std::process::exit(1) }
    }
}
"""


def inputs(root: Path) -> list[Path]:
    """Vendor inputs under `root`: a `.d`/`.raw` folder is one input (not descended), files by extension."""
    out = []
    for cur, dirs, files in os.walk(root):
        dirs.sort()
        out += [Path(cur) / d for d in dirs if d.lower().endswith(DIR_EXT)]
        dirs[:] = [d for d in dirs if not d.lower().endswith(DIR_EXT) and not d.startswith(("_", "."))]
        for f in sorted(files):
            low = f.lower()
            if low.endswith(".wiff2") and (Path(cur) / f[:-1]).exists():
                continue  # the .wiff beside it is the input
            if low.endswith(FILE_EXT):
                out.append(Path(cur) / f)
    return out


def unzip_all(root: Path, dest_root: Path) -> None:
    for z in sorted(root.rglob("*.zip")):
        dest = dest_root / z.relative_to(root)
        if dest.exists():
            continue
        dest.mkdir(parents=True)
        with zipfile.ZipFile(z) as zf:
            for m in zf.infolist():
                if str((dest / m.filename).resolve()).startswith(str(dest.resolve())):
                    zf.extract(m, dest)


def run(cmd: list, timeout: int) -> tuple:
    t = time.time()
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=timeout)
        return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace"), round(time.time() - t, 1)
    except subprocess.TimeoutExpired:
        return "timeout", "", "", round(time.time() - t, 1)


def info_summary(stdout: str) -> list:
    """What `file info --json` says of each sample, cut down to what the table shows."""
    try:
        files = json.loads(stdout).get("files", [])
    except json.JSONDecodeError:
        return []
    out = []
    for f in files:
        for s in f.get("samples", []):
            its = (s.get("items") or {}).get("items") or [{}]
            inf = its[0].get("info", {})
            ch = (s.get("channels") or {}).get("channels") or []
            out.append({"container": f.get("container"), "kind": inf.get("kind"), "ms1": inf.get("ms1"), "ms2": inf.get("ms2"),
                        "srm": inf.get("srm"), "instrument": inf.get("instrument"), "hr": its[0].get("hr"),
                        "max_level": inf.get("max_level"), "codes": sorted({c.get("code") for c in ch if c.get("code")})})
    return out


def sweep_one(cli: str, p: Path, rel: str, work: Path) -> dict:
    rec = {"rel": rel}
    code, so, se, _ = run([cli, "file", "info", str(p), "--json"], 600)
    rec["info_exit"], rec["info"] = code, info_summary(so)
    tmp = work / "tmp"
    shutil.rmtree(tmp, ignore_errors=True)
    tmp.mkdir(parents=True)
    code, _, se2, dt = run([cli, "file", "convert", str(p), "--out", str(tmp), "--report", str(tmp / "r.json"), "--workers", "2"], 1800)
    rec["conv_exit"], rec["conv_s"], rec["panic"] = code, dt, "panicked" in se + se2
    items = []
    if (tmp / "r.json").exists():
        for it in er.report_items(json.loads((tmp / "r.json").read_text())):
            conv = it.get("conversion") or {}
            items.append({"spectra": it.get("spectra"), "error": it.get("error"), "cause": it.get("cause"), "partial": conv.get("partial"),
                          "declared": conv.get("declared"), "read": conv.get("read"), "loss": conv.get("loss")})
    rec["items"] = items
    keep = work / "out" / key_of(rel)
    made = sorted(tmp.glob("*.mzML"))
    if made and sum(f.stat().st_size for f in made) < 4e8:
        keep.mkdir(parents=True, exist_ok=True)
        for f in made:
            shutil.move(str(f), keep / f.name)
    return rec


def key_of(rel: str) -> str:
    return rel.replace("/", "__").replace(":", "_")


def build_second(work: Path) -> Path:
    crate = work / "second"
    (crate / "src").mkdir(parents=True, exist_ok=True)
    (crate / "Cargo.toml").write_text(SECOND_TOML)
    (crate / "src" / "main.rs").write_text(SECOND_MAIN)
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=crate, check=True)
    return crate / "target" / "release" / "second"


def levels(sp: list) -> dict:
    return dict(sorted(collections.Counter(str(s["level"]) for s in sp).items()))


def compare(mine: dict, oth: dict) -> dict:
    """Two mzML of one run, spectrum by spectrum in file order: counts, then the worst difference of each kind."""
    a, b = mine["spectra"], oth["spectra"]
    out = {"n": [len(a), len(b)], "levels": [levels(a), levels(b)]}
    if len(a) != len(b) or not a:
        return out
    w = {"rt": 0.0, "level": 0, "points": 0, "ppm": 0.0, "da": 0.0, "tic": 0.0}
    for x, y in zip(a, b):
        if x["rt"] is not None and y["rt"] is not None:
            w["rt"] = max(w["rt"], abs(x["rt"] - y["rt"]))
        w["level"] += x["level"] != y["level"]
        xm, xi = er._drop_zeros(x["mz"] or [], x["intensity"] or [])
        ym, yi = er._drop_zeros(y["mz"] or [], y["intensity"] or [])
        sx, sy = sum(xi), sum(yi)
        if sx or sy:
            w["tic"] = max(w["tic"], abs(sx - sy) / max(abs(sx), abs(sy)))
        if len(xm) != len(ym):
            w["points"] += 1
            continue
        for u, v in zip(xm, ym):
            w["da"] = max(w["da"], abs(u - v))
            w["ppm"] = max(w["ppm"], abs(u - v) / abs(v) * 1e6 if v else 0.0)
    out.update(w)
    return out


def agrees(c: dict) -> bool:
    return (c["n"][0] == c["n"][1] and c["n"][0] > 0 and c.get("level") == 0 and c.get("points") == 0 and c.get("rt", 1) <= 1e-3
            and (c.get("ppm", 9) <= 1.0 or c.get("da", 9) <= 1e-3) and c.get("tic", 1) <= 1e-5)


def differs_in(c: dict) -> str:
    """The first kind of difference between the two readers, from the coarsest."""
    if c["n"][0] != c["n"][1]:
        return "number of spectra"
    if c.get("level") or c.get("rt", 0) > 1e-3:
        return "levels or times"
    if c.get("points"):
        return "number of points"
    return "intensities" if c.get("tic", 0) > 1e-5 else "m/z"


def cmd_sweep(a) -> int:
    base = dati_percorsi.percorso("dati/formati")
    if base is None:
        print("SKIPPED: no data")
        return 0
    work = Path(a.work)
    work.mkdir(parents=True, exist_ok=True)
    unzip_all(base, work / "unzip")
    todo = [(p, str(p.relative_to(base))) for p in inputs(base)]
    todo += [(p, "ZIP:" + str(p.relative_to(work / "unzip"))) for p in inputs(work / "unzip")]
    log = work / "sweep.jsonl"
    done = {json.loads(line)["rel"] for line in log.read_text().splitlines()} if log.exists() else set()
    second = build_second(work) if a.second else None
    with log.open("a") as fh:
        for p, rel in todo:
            if rel in done or (a.only and a.only not in rel):
                continue
            rec = sweep_one(str(er.find_cli(a.cli)), p, rel, work)
            mine = sorted((work / "out" / key_of(rel)).glob("*.mzML"))
            if second and not p.name.lower().endswith((".cdf", ".wiff2")):
                other = work / "tmp" / "second.mzML"
                code, _, se, _ = run([str(second), str(p), str(other)], 1200)
                rec["second"] = {"exit": code, "error": se.strip().splitlines()[-1][:160] if code != 0 and se.strip() else None}
                if code == 0 and len(mine) == 1:
                    rec["second"]["compare"] = compare(er.read_mzml(mine[0]), er.read_mzml(other))
            fh.write(json.dumps(rec) + "\n")
            fh.flush()
            print(rec["info_exit"], rec["conv_exit"], rel, file=sys.stderr, flush=True)
    return 0


# --- the public table -------------------------------------------------------------------------------------------

_ACC = re.compile(r"(MTBLS\d+|PXD\d+|ST\d{6}|zenodo_?\d+|Z\d{6,})", re.I)
_TESTS = {"pwiz": "ProteoWizard test data", "ThermoRawFileParser": "ThermoRawFileParser test data", "rawrr": "rawrr test data",
          "timsrust_tests": "timsrust test data"}


def source_of(rel: str) -> str:
    for k, v in _TESTS.items():
        if f"/{k}/" in "/" + rel:
            return v
    m = _ACC.search(rel)
    if not m:
        return "public deposit"
    acc = m.group(1)
    return "Zenodo " + re.sub(r"\D", "", acc) if acc[0] in "zZ" else acc.upper()


def refusal_label(cause: str | None) -> str | None:
    """What a refused row shows in the Acquisition column, from the `cause` of the convert report (a SCIEX TOF file says which scan type)."""
    c = cause or ""
    m = re.search(r"type=(.+)$", c) if "wiffScanType" in c else None
    if m:
        return m.group(1) + " (refused)"
    return {"err.file.wiffNeeds2": "needs .wiff2 (refused)", "err.file.wiffNoScan": "no .wiff.scan"}.get(c.split(" ")[0])


def acquisition(samples: list, items: list | None = None) -> str:
    kinds = sorted({s["kind"] for s in samples if s.get("kind")})
    if not kinds:
        kinds = [next((x for x in (refusal_label(it.get("cause")) for it in items or []) if x), "?")]
    lv = max((s.get("max_level") or 0 for s in samples), default=0)
    codes = sorted({c for s in samples for c in s.get("codes", [])})
    hr = any(s.get("hr") for s in samples)
    bits = ["+".join(kinds)] + ([f"MS{lv}"] if lv > 1 else []) + (["HR"] if hr else []) + ([" ".join(codes)] if codes else [])
    return ", ".join(bits)


def outcome(rec: dict) -> str:
    if rec.get("panic") or "timeout" in (rec["info_exit"], rec["conv_exit"]):
        return "crash"
    errs = {it["error"] for it in rec["items"] if it.get("error")}
    if errs:
        if errs <= UNSUPPORTED:
            return "refused"
        return "input not whole" if errs <= NOT_WHOLE else "fails"
    if rec["conv_exit"] == 3 or any(it.get("partial") for it in rec["items"]):
        return "partial"
    return "reads" if rec["conv_exit"] == 0 else "fails"


def evidence(rec: dict, by_input: dict, tree: dict | None = None) -> str:
    name = Path(rec["rel"]).name.rsplit(".", 1)[0]
    got = reference_tree.proof((tree or {}).get(rec["rel"], []))
    if got != "none":
        return got
    if name in by_input and rec["items"] and not any(it.get("error") for it in rec["items"]):
        return "reference: " + by_input[name]
    c = (rec.get("second") or {}).get("compare")
    if not c or c["n"][0] == 0:
        return "none"  # not read by the second reader, or a run of chromatograms only (it writes spectra)
    if agrees(c):
        return "second reader agrees"
    return "second reader differs: " + differs_in(c)


def proof_class(e: str) -> str:
    """The proof of a row without its numbers, for the totals."""
    if not e.startswith("reference (msconvert)"):
        return e.split(":")[0]
    tail = e.split(": ", 1)[1]
    return "reference (msconvert): " + ("equal" if tail == "equal" else "headers differ" if tail.startswith("data equal") else
                                        tail if tail.startswith("no MS") else "data differ")


# --- maker by type of experiment, counted from the rows of the table ------------------------------------------------

EXPERIMENTS = ("Full scan (MS1)", "Product ion (MS2)", "MS3", "MRM / SRM", "SIM", "Precursor ion", "Neutral loss")
MAKERS = {"Pfeiffer Vacuum": ("pfeiffer-qmp",), "Hiden Analytical": ("hiden-massoft",),
          "Agilent": ("agilent-d", "agilent-dx", "agilent-icp"), "Bruker": ("bruker-tdf", "bruker-tsf", "bruker-minitdf", "bruker-baf", "bruker-flex", "bruker-mcf", "bruker-mcf", "bruker-yep", "bruker-ftms", "varian-xms", "varian-sms", "bruker-lc"), "SCIEX": ("sciex-wiff", "wiff", "wiff2", "sciex-t2d"), "Shimadzu": ("shimadzu", "lcd"),
          "Thermo": ("thermo-raw", "thermo-isodat", "thermo-element"), "Waters": ("waters-raw", "waters-uep", "uep"), "PNNL (UIMF)": ("uimf",), "MOBILion": ("mbi",), "LECO": ("leco", "peg", "smp"), "TOFWERK": ("tofwerk-h5",), "Elementar": ("elementar-iarc",), "IONTOF": ("iontof",), "Rare instruments": ("advion-datx", "atomprobe", "mibi", "imc-mcd", "cameca", "quadstar", "shrimp", "nu-tof", "trift"), "Any maker (JEOL .jpf, JCAMP-DX)": ("jcamp",), "Any maker (GRAMS .spc)": ("grams-spc",), "Any maker (GAML)": ("gaml",), "Any maker (AnIML)": ("animl",), "JEOL (AccuTOF, FastFlight)": ("jeol-fastflight",), "G.A.S.": ("gas-mea",), "Any maker (text)": ("peak-text",), "PerkinElmer (TotalChrom)": ("totalchrom",), "Any maker (mzDB)": ("mzdb",), "Shimadzu (Axima)": ("axima-run",), "Any maker (ANDI-MS export)": ("andi-ms",)}
VERDICTS = ("equal", "different", "unsettled", "unchecked")
NO_MAKER = ("d", "raw")  # a folder or file refused before its maker is known
SECTION = "## By maker and type of experiment"
_ROW = re.compile(r"^\| ([^|]+) \| ([^|]+) \| ([^|]+) \| ([^|]+) \| (\d+) \| ([^|]+) \| ([^|]+) \|$")


def experiments(acq: str) -> set:
    """The types of experiment an Acquisition cell states. An MS2 level alone is a product-ion run only when nothing says it is an MRM, precursor-ion or
    neutral-loss one; a run that reaches MS3 is counted there, its MS2 is not claimed."""
    w = set(re.split(r"[, +]+", acq))
    out = {name for name, codes in ((EXPERIMENTS[3], {"MRM", "mrm"}), (EXPERIMENTS[4], {"SIM"}), (EXPERIMENTS[5], {"PREC"}), (EXPERIMENTS[6], {"NL"}),
                                    (EXPERIMENTS[2], {"MS3"}), (EXPERIMENTS[0], {"full", "EMS", "Q1"})) if w & codes}
    if w & {"EPI", "DDA"} or ("MS2" in w and not w & {"MRM", "PREC", "NL"}):
        out.add(EXPERIMENTS[1])
    return out


def verdict(proof: str) -> str:
    """What the comparison says of the data: `equal` (a header that differs is not the data), `different` from an independent converter, `unsettled` (the
    second reader disagrees and no reference says which of the two is right), `unchecked`."""
    if proof == "none" or proof.endswith("no MS scan there either"):
        return "unchecked"
    if " differs" not in proof and "differ in" not in proof:
        return "equal"  # `equal`, `second reader agrees`
    if proof.startswith("second reader"):
        return "unsettled"
    return "different" if set(re.split(r"[, ]+", proof.split(" in ", 1)[1])) & set(reference_tree.DATA) else "equal"


def table_rows(text: str) -> list:
    """(format, acquisition, files, outcome, proof) of each row of the detailed table."""
    got = (_ROW.match(line) for line in text.splitlines())
    return [(m[1], m[3], int(m[5]), m[6], m[7]) for m in got if m]


def matrix(rows: list) -> list:
    """Lines of the section: per maker and experiment the files read and what the comparisons say of them."""
    lost = {f for f, *_ in rows} - {f for v in MAKERS.values() for f in v} - set(NO_MAKER)
    if lost:
        raise SystemExit(f"formats without a maker in MAKERS: {sorted(lost)}")
    lines = [SECTION, "", "Counted from the rows below, so only from real public files. **equal**: the data are those of an independent "
             "program (headers may differ, see the row). **different**: some data differ from an independent converter. **unsettled**: a second open reader gives "
             "other data and no reference says which is right. **unchecked**: it opens, nothing was compared. "
             "**not tested**: no public file of that kind was tried; it says "
             "nothing about whether it works. A run with several types counts in each. Product ion includes data-dependent and SWATH runs. "
             "*Not read* counts the files refused, not whole or failed, whose type of experiment is often not known.", "",
             "| Maker | " + " | ".join(EXPERIMENTS) + " | Not read |", "|---" * (len(EXPERIMENTS) + 2) + "|"]
    for maker, formats in MAKERS.items():
        mine = [r for r in rows if r[0] in formats]
        cells = []
        for x in EXPERIMENTS:
            hit = [r for r in mine if x in experiments(r[1]) and r[3] in ("reads", "partial")]
            n, part = sum(r[2] for r in hit), sum(r[2] for r in hit if r[3] == "partial")
            said = [(v, sum(r[2] for r in hit if verdict(r[4]) == v)) for v in VERDICTS]
            text = f"{n} read" + (f" ({part} in part)" if part else "") + ": " + ", ".join(f"{k} {v}" for v, k in said if k)
            cells.append(text if n else "not tested")
        bad = sum(r[2] for r in mine if r[3] not in ("reads", "partial"))
        lines.append(f"| {maker} | " + " | ".join(cells) + f" | {bad} |")
    other = sum(r[2] for r in rows if r[0] in NO_MAKER)
    return lines + ["", f"{other} more inputs (`.d`, `.raw`) were not read before their maker was known.", ""]


def with_matrix(text: str) -> str:
    """`text` (the page) with the section rebuilt from its rows, before the detailed table."""
    head, rest = text.split("| Format | Instrument", 1)
    head = head.split(SECTION)[0].removesuffix("## Every file\n\n")
    return head + "\n".join(matrix(table_rows(text))) + "\n## Every file\n\n| Format | Instrument" + rest


def cmd_matrix(a) -> int:
    text = with_matrix(TABLE.read_text(encoding="utf-8"))
    if a.write:
        TABLE.write_text(text, encoding="utf-8")
    else:
        print("\n".join(matrix(table_rows(text))))
    return 0


def cmd_table(a) -> int:
    work = Path(a.work)
    recs = [json.loads(line) for line in (work / "sweep.jsonl").read_text().splitlines()]
    # the result of `external_reference.py --json`, by the name of the input: equal, or the checks that differ
    by_input = {}
    if (work / "reference.json").exists():
        inputs_of = {d["name"]: Path(d["input"]).name.rsplit(".", 1)[0] for d in json.loads(er.MANIFEST.read_text())["datasets"]}
        for r in json.loads((work / "reference.json").read_text()):
            bad = sorted(k for k, v in (r.get("failed") or {}).items() if v)
            by_input[inputs_of[r["name"]]] = "differs in " + ", ".join(bad) if bad else "equal"
    tree = collections.defaultdict(list)
    if (work / "reference_tree.jsonl").exists():
        for line in (work / "reference_tree.jsonl").read_text().splitlines():
            tree[json.loads(line)["rel"]].append(json.loads(line))
    rows = collections.Counter()
    for r in recs:
        rel = r["rel"].removeprefix("ZIP:")
        if rel.startswith("privati/"):
            continue  # the owner's own files: never in the public table
        s = r["info"]
        container = next((x["container"] for x in s if x.get("container")), None) or Path(rel).suffix.lstrip(".").lower()
        instr = next((x["instrument"] for x in s if x.get("instrument")), None) or "not stated in the file"
        rows[(container, instr, acquisition(s, r["items"]), source_of(rel), outcome(r), evidence(r, by_input, tree))] += 1
    lines = ["# Reader coverage: what was tried and with what proof", "",
             "Generated by `python3 tools/reader_coverage.py table --write` (do not edit by hand; method and findings: "
             "`docs/agenti/reader-coverage.md`). One row per format, instrument, acquisition and public dataset; the data stay in the "
             "private data repository.", "",
             "- **reads**: opened and converted with no error. **partial**: part of the run was read and the loss is stated. "
             "**refused**: a format or instrument the program says it does not read. **input not whole**: the deposited file is cut or "
             "unfinished. **fails**: an error on a file that should be read.",
             "- Proof: **reference** = compared with the mzML an independent converter wrote for the same run "
             "(`tools/external_reference.py`); **reference (msconvert)** = the same comparison for each sample of the file against "
             "the mzML ProteoWizard msconvert wrote with the vendor libraries: `equal`, or the data (count, level, time, points, m/z, "
             "intensity, traces) equal and the named header checks different, or the named checks different; **second reader** = compared spectrum by spectrum with the OpenMassSpec readers; "
             "**none** = it opens, nothing independent was compared.", "",
             "| Format | Instrument (as the file states it) | Acquisition | Dataset | Files | Outcome | Proof |", "|---|---|---|---|---|---|---|"]
    for (c, i, q, src, o, e), n in sorted(rows.items()):
        lines.append(f"| {c} | {i} | {q} | {src} | {n} | {o} | {e} |")
    tot = collections.Counter((k[4], proof_class(k[5])) for k in rows.elements())
    lines += ["", "## Totals", "", "| Outcome | Proof | Files |", "|---|---|---|"] + [f"| {o} | {e} | {n} |" for (o, e), n in sorted(tot.items())]
    text = with_matrix("\n".join(lines) + "\n")
    if a.write:
        TABLE.write_text(text)
    else:
        print(text)
    return 0


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("command", choices=("sweep", "references", "table", "matrix"))
    ap.add_argument("--cli", help="mzlab-cli to run (default: target/release, built if absent)")
    ap.add_argument("--work", default=str(Path(tempfile.gettempdir()) / "reader-coverage"), help="work folder (default: in the temp folder)")
    ap.add_argument("--second", action="store_true", help="also convert with the OpenMassSpec readers and compare")
    ap.add_argument("--only", help="only the inputs whose path contains this text")
    ap.add_argument("--write", action="store_true", help="table, matrix: write docs/reader-coverage.md instead of printing it")
    a = ap.parse_args(argv)
    if a.command == "references":
        return reference_tree.run(Path(a.work), er.find_cli(a.cli), a.only)
    return {"sweep": cmd_sweep, "table": cmd_table, "matrix": cmd_matrix}[a.command](a)


if __name__ == "__main__":
    sys.exit(main())
