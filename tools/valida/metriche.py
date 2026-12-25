"""Metrics of a feature table against the truth and against another table. Everything is a pure function of the tables (numpy only, no randomness)."""
from __future__ import annotations

import numpy as np

from .tabelle import Table


def righe(tab: Table) -> dict:
    per_file = [int(len(tab.presenti(k))) for k in range(len(tab.campioni))]
    return {"righe": int(len(tab)), "per_file": dict(zip(tab.campioni, per_file)), "mediana_per_file": float(np.median(per_file)) if per_file else 0.0}
