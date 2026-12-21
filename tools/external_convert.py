#!/usr/bin/env python3
"""Runs `mzlab-cli file convert` for the vendor-reference harness (tools/external_reference.py) and reads its `--report`.
A partial conversion (exit 3) is compared, not refused, and the harness says it was partial. Standard library only; a dev tool."""
import json, subprocess
from pathlib import Path


def convert(cli: Path, src: Path, sample: str | None, peaks: str, out: Path) -> tuple[Path, dict]:
    """(mzML path, info). info keeps the exit code and the loss of the report: {exit, partial, declared, read, loss}."""
    one = ["--sample", str(sample)] if sample else []
    rep = out / "report.json"
    p = subprocess.run([str(cli), "file", "convert", str(src), *one, "--out", str(out), "--compression", "none", "--peaks", peaks,
                        "--fresh", "--workers", "1", "--report", str(rep)], capture_output=True, text=True, timeout=1800)
    rows = report_items(json.loads(rep.read_text())) if rep.exists() else []
    good = [r for r in rows if r.get("output")]
    # exit 3 is a declared partial read (the output exists and the loss is in the report): it is compared, not refused
    if p.returncode not in (0, 3) or not good:
        cause = "; ".join(f"{r.get('error')} {r.get('cause') or ''}".strip() for r in rows if r.get("error"))
        raise RuntimeError(f"convert exit {p.returncode}: {cause or p.stderr.strip()[-400:]}")
    conv = good[0].get("conversion") if isinstance(good[0].get("conversion"), dict) else {}
    info = {"exit": p.returncode, "partial": p.returncode == 3 or conv.get("partial") is True}
    info.update({k: conv[k] for k in ("declared", "read", "loss") if k in conv})
    return Path(good[0]["output"]), info


def report_items(rep) -> list:
    """The items of a `--report` file: `convert/1` is an object with `items`; a bare array is accepted too."""
    rows = rep.get("items", []) if isinstance(rep, dict) else rep
    return [r for r in rows if isinstance(r, dict)]
