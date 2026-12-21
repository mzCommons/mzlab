"""Optional ESI builds. Preserve replicates, separate MSnLib energy groups and never mix pseudo-MS2 into measured packages."""
from collections import Counter
from contextlib import ExitStack
from pathlib import Path

import librerie_extra as extra

# A missing or unfamiliar type is not evidence of an individual scan.
TYPES = {
    "SINGLE_SCAN": ("single", "Individual scans"),
    "SINGLE_BEST_SCAN": ("best", "Best scans by energy"),
    "SAME_ENERGY": ("same", "Same-energy aggregates"),
    "ALL_MSN_TO_PSEUDO_MS2": ("pseudo", "Pseudo-MS2 from MSn"),
}
PROFILE = "replicates-v1"


class EnergyFiles:
    """Collect extra records during the same read as the usual ALL_ENERGIES package."""

    def __init__(self, cache: Path):
        self.cache = cache
        self.stack = ExitStack()
        self.outputs = {}
        self.counts = Counter()
        self.rejected = Counter()

    def collect(self, pol, fields, record):
        kind = fields.get("SPECTYPE", "").upper()
        if kind not in TYPES:
            self.rejected["unclassified" if kind != extra.MSNLIB_KEEP_TYPE else "filtered"] += 1
            return
        if not extra.ms2(fields) or not extra.precursor(fields) > 0 or not extra.has_peaks(record):
            self.rejected["filtered"] += 1
            return
        if not extra.terms_ok(record, "CC-BY-4.0"):
            self.rejected["terms"] += 1
            return
        key = f"msnlib-{TYPES[kind][0]}-{pol}"
        if key not in self.outputs:
            path = self.cache / (key + ".mgf")
            self.outputs[key] = self.stack.enter_context(path.open("w", encoding="utf-8", newline="\n"))
        extra.write(self.outputs[key], record, "CC-BY-4.0")
        self.counts[key] += 1

    def close(self):
        self.stack.close()

    def entries(self, files):
        return {key: {"file": key + ".mgf", "records": count, "licence": "CC-BY-4.0", "sources": files}
                for key, count in self.counts.items()}


def profiles(pol, inputs, parts, cache, packages):
    """Yield optional build plans without changing the order, attribution or caps of the baseline."""
    if pol not in ("pos", "neg"):
        return
    if inputs:
        expanded = [{**part, "attribution": part["attribution"].replace("repeats merged", "replicates retained")}
                    for part in parts]
        yield f"mzlab-expanded-{pol}", "Expanded MS2", "expanded", [(f, None) for f, _ in inputs], expanded
    for kind, (tag, label) in TYPES.items():
        key = f"msnlib-{tag}-{pol}"
        entry = packages.get(key)
        if not entry or not entry["records"]:
            continue
        note = extra.MSNLIB_ATTRIBUTION.split("Changed by mzLab:")[0] + f"Changed by mzLab: {kind}, converted to .mzlib with replicates retained."
        source = {"source": "MSnLib", "records": entry["records"], "attribution": note}
        yield key, f"MSnLib · {label}", tag, [(cache / entry["file"], None)], [source]
