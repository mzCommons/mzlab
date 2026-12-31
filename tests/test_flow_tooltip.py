"""Flow form texts: the label shown for a parameter (x-label or title) has at most 8 words and its tooltip (x-tip or description) is one sentence of at most 20
words; the help of the CLI (title and description) is the one this branch started from on origin/main. Parameters that still break the first rule are listed in EXCEPTIONS, which can only shrink."""
import json
import re
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
FILES = sorted(p.relative_to(ROOT).as_posix() for pat in ("docs/schemi/steps*.json", "mzfinder/steps-*.json") for p in ROOT.glob(pat))
MAX_LABEL, MAX_TIP = 8, 20


def _params(step):
    for name, p in step.get("params", {}).get("properties", {}).items():
        yield f"{step['id']}.{name}", p
    for alg in step.get("algorithms", []):
        for name, p in alg.get("params", {}).get("properties", {}).items():
            yield f"{step['id']}.{alg['id']}.{name}", p


def _steps(text):
    # steps-1.json style files are one JSON document with a "steps" list or a list of steps
    d = json.loads(text)
    return d["steps"] if isinstance(d, dict) and "steps" in d else d if isinstance(d, list) else [d]


def _words(s):
    return len(s.split())


def _one_sentence(s):
    return not re.search(r"[.!?]\s+[A-Z]", re.sub(r"\b(e\.g|i\.e)\.", "", s.strip().rstrip(".!?")) + " ")


def _breaks(p):
    label, tip = p.get("x-label") or p.get("title", ""), p.get("x-tip") or p.get("description", "")
    return _words(label) > MAX_LABEL or (tip != "" and (_words(tip) > MAX_TIP or not _one_sentence(tip)))


def _all():
    for f in FILES:
        for step in _steps((ROOT / f).read_text(encoding="utf-8")):
            yield from ((f"{f}:{k}", p) for k, p in _params(step))


# only the parameters of the steps the form shows with a short text are exempt from being listed: the rest are listed here, and the list can only shrink
EXCEPTIONS = set((ROOT / "tests" / "flow_tooltip_exceptions.txt").read_text().split()) if (ROOT / "tests" / "flow_tooltip_exceptions.txt").exists() else set()


def test_labels_and_tips_are_short():
    bad = {k for k, p in _all() if _breaks(p)}
    new = sorted(bad - EXCEPTIONS)
    assert not new, f"{len(new)} parameters have a label over {MAX_LABEL} words or a tip that is not one sentence of {MAX_TIP} words (add x-label/x-tip): {new[:10]}"
    fixed = sorted(EXCEPTIONS - bad)
    assert not fixed, f"remove from tests/flow_tooltip_exceptions.txt: {fixed[:10]}"


# Descriptions that were reworded on purpose because the behaviour changed: key -> the exact new text. The title is still checked; the new text is pinned,
# so a later accidental change fails here. Add a key only in the PR that changes the behaviour, and say why in the PR body.
REWORDED = {
    # the run measures the uncertainty itself when the step gives none (FLOW-MASS-UNC-AUTO)
    "tp.link.mass_unc": "Uncertainty of the mass calibration of the files, for instance the residual of a calibration check. A wider window than 5 ppm follows it, and of the rows of the parent mass those whose error fits it come first; the error of each is in the record of the choice. Empty: the quality check of the run measures it when the parent choice depends on it and enough reference ions are found, else a 5 ppm window with no ranking by mass; a value you write always wins",
    # the wider search from the fragments adds formulas the MS1 list lacks (FORMULA-BOTTOM-UP)
    "formula.ms2.by_feature": "Writes the features of `formula.ms1` again, the candidates of each feature ordered with its most intense MS2 spectrum (spectra named by `spectra.ms2` with the feature table); a feature without a spectrum keeps its order. With 5 peaks or more, formulas the MS1 list lacks (F, Cl, Br, I too) are added from the fragments",
    # an empty parent logP takes the Crippen logP of the parent structure (FLOW-TP-PARENT-LOGP)
    "tp.pillars.parent_logp": "Crippen logP of the parent (as Drawing gives it); empty takes the logP of the parent structure, none without one. A row whose rules give no side, and whose structure has a predicted logP, is read by the change of logP",
    # a blank control is read as the mean of the blanks, not as their largest (BLANK-REFERENCE)
    "table.conditions.factor": "A condition passes with a mean area at least this many times the blank or the largest other control",
    # only the bond-wise fragmenter has this limit (INSILICO-TREE)
    "spectra.insilico.max_bonds": "A candidate is broken bond by bond up to this many bonds; the fragment tree cuts them all",
    "features.detect.centroid": "auto centroids a file whose MS1 scans are mostly profile mode (the engine of spectra.centroid) before detecting, at unit and at high resolution; "
    "on does it for every file with profile scans; off detects the profile points as they are",
    # the unit of a series is any formula (SERIES-FREE-UNIT)
    "table.kmd.unit": "Unit of the Kendrick mass: a formula such as C2H4O, or all to try every common unit",
    "table.halogen.series": "Repeating unit of the homologous series searched: a formula such as C2H4O, both (CH2 and CF2), all (every common unit), or off",
    # the area is now measured from the foot of the peak, and `area_from` acts only on an area down to zero (FEATURE-AREA-FROM-BASE)
    "features.detect.area_from": "Xic integrates the quality trace of the row by trapezoid on the real retention times, so scans spaced unevenly by MS2 events keep their weight; "
    "an area from the foot is always this one; window (the former default) sums every point of the quality window over the row's scans.",
    # the ions of these scans follow the ion quantum or the step time, never the fill time (ION-COUNT-PER-SCAN)
    "quant.targets.fill_ms": "Fill time of an ems or epi scan (ions on); it never changes the ions, they follow the step time",
    "quant.targets.scan_s": "Scan time of a q1, ems or epi scan (ions on), with step_da, mass_lo and mass_hi; 0 = not given",
    "quant.targets.step_da": "Step of a q1, ems or epi scan (ions on); 0 = not given",
    "quant.targets.mass_lo": "Lowest mass of a q1, ems or epi scan (ions on); 0 = not given",
    "quant.targets.mass_hi": "Highest mass of a q1, ems or epi scan (ions on); 0 = not given",
    # the t0 of a series no longer enters the other series (QUANT-T0-SERIES)
    "quant.kinetics.use_t0": "A t0 file starts its own series, or every series when it has none, at its time (0 if unknown).",
    # the adduct is now applied to a neutral formula too, not only to the formula of a molecule of the list (MSN-ROOT-ADDUCT)
    "spectra.msn_graph.formula": 'A neutral formula (C13H24N4O3S) takes `adduct`; an ion (C13H25N4O3S+, C13H24N4O3S+H or "C13H24N4O3S [M+H]+") is used as written; empty = masses only, no sub-formulas',
    "spectra.msn_graph.adduct": 'Adduct written after a neutral `formula` or the formula of `molecule`, e.g. [M+H]+ or [M-H]-; an ion keeps its own; empty = `formula` is the ion as written. One the graph cannot read gives the warning `warn.msngrafo.badFormula`',
}


def _main(path):
    # the point where this branch left main: on a branch behind main, a text that main changed later is not a change of the branch
    base = subprocess.run(["git", "merge-base", "HEAD", "origin/main"], cwd=ROOT, capture_output=True, text=True).stdout.strip() or "origin/main"
    try:
        out = subprocess.run(["git", "show", f"{base}:{path}"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        pytest.skip("origin/main not available")
    return out


@pytest.mark.parametrize("path", FILES)
def test_cli_help_is_unchanged(path):
    try:
        old = {k: p for step in _steps(_main(path)) for k, p in _params(step)}
    except json.JSONDecodeError:
        pytest.skip("not in origin/main")
    new = {k: p for step in _steps((ROOT / path).read_text(encoding="utf-8")) for k, p in _params(step)}
    for k, p in old.items():
        if k in new and k in REWORDED:
            assert (new[k].get("title"), new[k].get("description")) == (p.get("title"), REWORDED[k]), k
        elif k in new:
            assert (new[k].get("title"), new[k].get("description")) == (p.get("title"), p.get("description")), k
