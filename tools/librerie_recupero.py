"""MassBank ESI MS2 records that `librerie_pacchetti.keep` leaves out for a missing line, not for their science (#6251). They enter `mzlab-pos` and `mzlab-neg` as a source of their own.
Two gaps: no `IONIZATION` line though the instrument type says ESI (4,430 free records of release 2026.03), and no precursor m/z though the record states its exact mass and
adduct (2,770 records, some with both gaps). The licence, polarity and peak rules are those of `keep`. Each completed record says what was added, next to its authors."""
from __future__ import annotations

import re
import zipfile
from pathlib import Path

import librerie_pacchetti as pack

NOTE = "Records without an ionisation line taken as ESI from their instrument type; a missing precursor m/z calculated from the exact mass and the adduct of the record."
# m/z of the ion minus the mass of the molecule. Only adducts whose value agrees within 0.005 Da on about 99 % of the records that state both.
ADDUCT_SHIFT = {"[M+H]+": 1.007276, "[M+Na]+": 22.989218, "[M+NH4]+": 18.033826, "[M-H]-": -1.007276, "[M+HCOO]-": 44.998203}
ABOVE_ION = 3.0          # Da: isotopes of the ion are allowed, a fragment above them says that the mass or the adduct is wrong
HAS_MZ = re.compile(r"^MS\$FOCUSED_ION:\s*PRECURSOR_M/Z\s+\d", re.M)


def with_esi_line(text: str) -> str:
    """The record with the `IONIZATION ESI` line its instrument type gives; the same text when it names an ionisation or another technique."""
    kind = (pack._field(text, "AC$INSTRUMENT_TYPE:") or "").upper().split("-")
    if pack._ms(text, "IONIZATION") or "ESI" not in kind:
        return text
    return re.sub(r"^(AC\$MASS_SPECTROMETRY:\s*ION_MODE\s+.*)$", r"\1\nAC$MASS_SPECTROMETRY: IONIZATION ESI", text, count=1, flags=re.M)


def with_precursor(text: str) -> str:
    """The record with the precursor m/z its exact mass and adduct give; the same text when it has one or they cannot give it."""
    adduct = re.search(r"^MS\$FOCUSED_ION:\s*(?:PRECURSOR_TYPE|ION_TYPE)\s+(\S+)", text, re.M)
    mass = re.fullmatch(r"\d+(\.\d+)?", (pack._field(text, "CH$EXACT_MASS:") or "").strip())
    if HAS_MZ.search(text) or not adduct or not mass or float(mass[0]) <= 0 or adduct[1] not in ADDUCT_SHIFT:
        return text
    mz = float(mass[0]) + ADDUCT_SHIFT[adduct[1]]
    peaks = re.findall(r"^\s+(\d+(?:\.\d+)?)\s", text.partition("PK$PEAK:")[2], re.M)
    if any(float(p) > mz + ABOVE_ION for p in peaks):
        return text
    text = re.sub(r"^MS\$FOCUSED_ION:\s*PRECURSOR_M/Z.*\n", "", text, flags=re.M)       # a line without a number (`N/A`)
    return re.sub(r"^MS\$FOCUSED_ION:", f"MS$FOCUSED_ION: PRECURSOR_M/Z {mz:.5f}\nMS$FOCUSED_ION:", text, count=1, flags=re.M)


def declare(text: str, added: str) -> str:
    """The note goes in the authors line: the package keeps it, and the search results, the reports and the exports show it."""
    note = f"[completed by mzLab: {added}]"
    if re.search(r"^AUTHORS:", text, re.M):
        return re.sub(r"^(AUTHORS:.*?)\s*$", lambda m: f"{m[1]} {note}", text, count=1, flags=re.M)
    return re.sub(r"^(LICENSE:)", lambda m: f"AUTHORS: {note}\n{m[1]}", text, count=1, flags=re.M)


def recovered(text: str) -> tuple[str, str] | None:
    """(`pos` or `neg`, completed record) when only a missing line keeps the record out, else None."""
    esi = with_esi_line(text)
    full = with_precursor(esi)
    kept = pack.keep(full) if full != text and HAS_MZ.search(full) else None
    if not kept or kept[0] not in ("pos", "neg"):
        return None
    added = "; ".join(what for what, changed in (("ESI from the instrument type", esi != text), ("precursor m/z from the exact mass and the adduct", full != esi)) if changed)
    return kept[0], declare(full, added)


def collect(zpath: Path, work: Path) -> dict[str, tuple[Path, dict]]:
    """Writes `recovered-pos.txt` and `recovered-neg.txt`; per polarity with records: the file and its entry for the package's `parts`."""
    counts = {"pos": 0, "neg": 0}
    files = {p: work / f"recovered-{p}.txt" for p in counts}
    with zipfile.ZipFile(zpath) as z, files["pos"].open("w", encoding="utf-8", newline="\n") as pos, files["neg"].open("w", encoding="utf-8", newline="\n") as neg:
        for info in z.infolist():
            base = info.filename.rsplit("/", 1)[-1]
            if info.is_dir() or not (base.startswith("MSBNK-") and base.endswith(".txt")):
                continue
            got = recovered(z.read(info).decode("utf-8", "replace"))
            if got:
                counts[got[0]] += 1
                (pos if got[0] == "pos" else neg).write(got[1] if got[1].endswith("\n") else got[1] + "\n")
    text = f"{pack.ATTRIBUTION} {NOTE}"
    return {p: (files[p], {"source": "MassBank Europe (completed records)", "records": n, "attribution": text}) for p, n in counts.items() if n}


def add(inputs: list, parts: list, completed: tuple[Path, dict] | None) -> None:
    """Appends the completed records of a polarity, after the other sources: a repeat of another record then keeps the other one."""
    if completed:
        inputs.append((completed[0], None))
        parts.append(completed[1])
