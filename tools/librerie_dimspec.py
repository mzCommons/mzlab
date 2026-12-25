"""The PFAS spectra of NIST DIMSpec (SQLite, doi:10.18434/mds2-2905) that a reference standard confirms, as MSP records for `mzlab-pos` and `mzlab-neg` (#8058).
DIMSpec keeps the scans of each chromatographic peak, not one library spectrum: `consensus` joins the MS2 scans of a peak. Only ESI peaks of identification level 1 enter
(1a confirmed, 1b indistinguishable from the standard); the others are candidates from fragments or formula. The file, its SHA-256 and its page are those of `dimspec-pfas` in
tools/librerie_catalogo.json. The NIST open licence allows a changed copy when NIST is named and the change is stated with its date: each record says both next to its authors."""
from __future__ import annotations

import contextlib
import hashlib
import json
import sqlite3
from collections.abc import Callable, Iterable
from pathlib import Path

CATALOG = Path(__file__).resolve().parent / "librerie_catalogo.json"
SOURCE = "NIST DIMSpec"
LICENCE = "NIST open licence"
CHANGE = "MS2 scans of one chromatographic peak joined into one spectrum, 24 December 2026"
ATTRIBUTION = ("Spectra of per- and polyfluoroalkyl substances from the Database Infrastructure for Mass Spectrometry of the National Institute of Standards and Technology "
               "(NIST DIMSpec, doi:10.18434/mds2-2905), under the NIST open licence (https://www.nist.gov/open/license), provided \"as is\". "
               f"Changed by mzLab: only the ESI peaks confirmed with a reference standard; {CHANGE}.")
WEAK_SCAN = 0.1          # a scan with less than this part of the signal of the strongest one lies on the edge of the peak
JOIN_DA = 0.01           # the smallest mass error that DIMSpec states for its spectra (`msminerror`)
ION_MODE = {"positive": ("pos", "P"), "negative": ("neg", "N")}
ALIASES = {"Preferred Name": "name", "InChIKey": "key", "InChI": "inchi", "SMILES": "smiles"}
PEAKS = """SELECT p.id, p.precursor_mz, p.rt_centroid, i.name, pol.name, m.ce_value, u.name, c.id, c.name, c.formula
FROM peaks p JOIN samples s ON s.id = p.sample_id JOIN ms_methods m ON m.id = s.ms_methods_id JOIN norm_ionization ion ON ion.id = m.ionization
JOIN norm_polarity_types pol ON pol.id = m.polarity JOIN norm_ce_units u ON u.id = m.ce_units JOIN norm_ion_states i ON i.id = p.ion_state
JOIN norm_peak_confidence conf ON conf.id = p.identification_confidence JOIN (SELECT DISTINCT peak_id, compound_id FROM compound_fragments) f ON f.peak_id = p.id
JOIN compounds c ON c.id = f.compound_id WHERE ion.acronym = 'ESI' AND conf.level1 = '1' ORDER BY p.id, c.id"""
INSTRUMENT = """SELECT d.vendor_model, t.acronym FROM peaks p JOIN samples s ON s.id = p.sample_id JOIN ms_descriptions d ON d.ms_methods_id = s.ms_methods_id
JOIN norm_ms_types t ON t.id = d.ms_types_id WHERE p.id = ?"""
Scan = list[tuple[float, float]]


def consensus(scans: Iterable[Scan]) -> Scan:
    """One spectrum from the MS2 scans of a peak: weak scans left out, m/z within `JOIN_DA` joined (mean weighted by intensity, intensities added), and a fragment kept when at
    least half of the scans have it."""
    all_scans = [[(mz, i) for mz, i in scan if i > 0] for scan in scans]
    totals = [sum(i for _, i in scan) for scan in all_scans]
    used = [scan for scan, total in zip(all_scans, totals, strict=True) if total and total >= WEAK_SCAN * max(totals)]
    groups: list[list[tuple[float, float, int]]] = []
    for mz, i, n in sorted((mz, i, n) for n, scan in enumerate(used) for mz, i in scan):
        if groups and mz - groups[-1][-1][0] <= JOIN_DA / 2 and mz - groups[-1][0][0] <= 2 * JOIN_DA:
            groups[-1].append((mz, i, n))
        else:
            groups.append([(mz, i, n)])
    out = []
    for g in groups:
        if 2 * len({n for _, _, n in g}) >= len(used):
            total = sum(i for _, i, _ in g)
            out.append((sum(mz * i for mz, i, _ in g) / total, total))
    return out


def read_scans(db: sqlite3.Connection, peak: int) -> list[Scan]:
    rows = db.execute("SELECT measured_mz, measured_intensity FROM ms_data WHERE peak_id = ? AND ms_n = 2 ORDER BY id", (peak,))
    return [list(zip(map(float, mz.split()), map(float, i.split()), strict=True)) for mz, i in rows if mz]


def msp(db: sqlite3.Connection, row: tuple, spectrum: Scan) -> str:
    peak, mz, rt, adduct, polarity, ce, unit, compound, name, formula = row
    ids = {ALIASES[kind]: alias for kind, alias in db.execute(
        "SELECT r.name, a.alias FROM compound_aliases a JOIN norm_analyte_alias_references r ON r.id = a.alias_type WHERE a.compound_id = ? ORDER BY a.rowid DESC", (compound,))
        if kind in ALIASES}
    parts = {kind: model for model, kind in db.execute(INSTRUMENT, (peak,))}
    head = {"Name": ids.get("name") or name, "DB#": f"DIMSpec-PFAS-{peak}", "InChIKey": ids.get("key"), "InChI": ids.get("inchi"), "SMILES": ids.get("smiles"), "Formula": formula,
            "Precursor_type": adduct, "PrecursorMZ": mz, "Ion_mode": ION_MODE[polarity][1], "Instrument": next(iter(parts.values()), None),
            "Instrument_type": "LC-ESI-QTOF" if "TOF" in parts else "LC-ESI-QFT" if "Orbi" in parts else None,
            "Collision_energy": f"{ce} {'V' if unit == 'volts' else 'NCE'}", "RetentionTime": rt, "License": LICENCE,
            "Authors": f"National Institute of Standards and Technology (NIST) [changed by mzLab: {CHANGE}]", "Num Peaks": len(spectrum)}
    return "".join(f"{k}: {v}\n" for k, v in head.items() if v not in (None, "")) + "".join(f"{m:.5f} {i:.4f}\n" for m, i in spectrum) + "\n"


def convert(path: Path, work: Path) -> dict[str, tuple[Path, dict]]:
    """Writes `dimspec-pos.msp` and `dimspec-neg.msp`; per polarity with records: the file and its entry for the package's `parts`."""
    texts: dict[str, list[str]] = {"pos": [], "neg": []}
    with contextlib.closing(sqlite3.connect(f"{path.resolve().as_uri()}?mode=ro", uri=True)) as db:
        for row in db.execute(PEAKS).fetchall():
            spectrum = consensus(read_scans(db, row[0]))
            if spectrum and row[4] in ION_MODE:
                texts[ION_MODE[row[4]][0]].append(msp(db, row, spectrum))
    out = {}
    for pol, records in texts.items():
        if records:
            dest = work / f"dimspec-{pol}.msp"
            dest.write_text("".join(records), encoding="utf-8", newline="\n")
            out[pol] = (dest, {"source": SOURCE, "records": len(records), "attribution": ATTRIBUTION})
    return out


def pinned() -> tuple[str, str]:
    """Download address and SHA-256 of the file, from the hand-written catalog."""
    entry = next(s for s in json.loads(CATALOG.read_text(encoding="utf-8"))["sources"] if s["id"] == "dimspec-pfas")
    return entry["download"], entry["sha256"]


def prepare(cache: Path | None, work: Path, download: Callable[[str, Path, str], None], sources: dict | None = None) -> dict[str, tuple[Path, dict]]:
    """The records per polarity; none without a cache folder. The file stays in `cache` and is downloaded again when its SHA-256 differs. `sources` ({"dimspec": path})
    replaces the download in tests. An unreachable source gives a warning and no records."""
    if sources is not None:
        return convert(sources["dimspec"], work) if "dimspec" in sources else {}
    if cache is None:
        return {}
    url, want = pinned()
    path = cache / "dimspec_nist_pfas.sqlite"
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != want:
        print("downloading NIST DIMSpec")
        try:
            download(url, path, want)
        except ConnectionError as e:
            print(f"::warning::NIST DIMSpec not added: the download failed ({e})")
            return {}
    return convert(path, work)
