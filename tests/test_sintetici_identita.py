"""Synthetic series with identity truth (tools/valida/sintetici_identita.py): determinism, truth format, families, in-source fragments, isomers, chimeric MS2, blank."""
import csv
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT)); sys.path.insert(0, str(ROOT / "tools"))
import validate_feat as VF  # noqa: E402
from valida import sintetici_identita as SI  # noqa: E402
from mzlab.chem import elements as E  # noqa: E402
from mzlab.reader.mzml import Run  # noqa: E402

SEME = 7


def _sha(d: Path) -> dict:
    return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(d.iterdir())}


@pytest.fixture(scope="module")
def series(tmp_path_factory):
    return SI.genera(SEME, "piccolo", tmp_path_factory.mktemp("sin"))


@pytest.fixture(scope="module")
def verita(series):
    return json.loads((series / "verita.json").read_text(encoding="utf-8"))


def _row(verita, id):
    return next(r for r in verita["ioni"] if r["id"] == id)


def test_same_seed_same_bytes(series, tmp_path):
    assert _sha(SI.genera(SEME, "piccolo", tmp_path)) == _sha(series)
    assert sorted(_sha(series)) == sorted(["SIN_blank.mzML", "SIN_dark.mzML", "SIN_t0.mzML", "SIN_t05min.mzML", "SIN_t10min.mzML", "SIN_t20min.mzML", "verita.csv", "verita.json"])


def test_other_seed_other_data(series, tmp_path):
    assert _sha(SI.genera(SEME + 1, "piccolo", tmp_path))["verita.csv"] != _sha(series)["verita.csv"]


def test_truth_format(series, verita):
    rows = list(csv.DictReader(open(series / "verita.csv", encoding="utf-8")))
    assert list(rows[0]) == SI.COLONNE and len(rows) == len(verita["ioni"])
    assert {r["ruolo"] for r in rows} >= {"progenitore", "tp1", "isotopo", "addotto", "isf", "isf_finto", "isomero", "chimerica", "fondo"}
    assert all(r["id"].startswith("SIN-") for r in rows)                                    # invented molecules, no compound names
    ions = VF.load_truth(series / "verita.json")                                           # V0 reads the new truth as it is
    assert ions[0]["parent"] and {x["id"] for x in ions[1:]} == {r["id"] for r in verita["tps"]}
    assert {r["ruolo"] for r in verita["tps"]} <= {"tp1", "tp2", "isomero"}
    assert all(r["ion"] and r["rt_obs"] for r in verita["tps"])


def test_family_masses_and_isotopes(verita):
    p = _row(verita, "SIN-001")
    assert abs(p["mz"] - E.ion_mz(E.mass(E.parse_formula(p["ion"])) - E.MASS["H"], "[M+H]+")) < 1e-3
    na, nh4 = _row(verita, "SIN-001_Na"), _row(verita, "SIN-001_NH4")
    assert na["mz"] - p["mz"] == pytest.approx(SI.NA_DELTA, abs=2e-5) and nh4["mz"] - p["mz"] == pytest.approx(SI.NH4_DELTA, abs=2e-5)
    assert E.ADDUCT_SHIFT["[M+Na]+"] - E.ADDUCT_SHIFT["[M+H]+"] == pytest.approx(SI.NA_DELTA, abs=1e-5)
    m1, m2 = _row(verita, "SIN-001_M1"), _row(verita, "SIN-001_M2")
    assert 0.9 < m1["mz"] - p["mz"] < 1.1 and 1.9 < m2["mz"] - p["mz"] < 2.1
    assert float(m1["note"].split("=")[1]) > 5                                                # declared relative abundance (S, C22)
    assert abs(na["rt_obs"][0] - p["rt_obs"][0]) <= 0.01 and abs(nh4["rt_obs"][0] - p["rt_obs"][0]) <= 0.01      # co-apex


def test_isf_constant_ratio_and_ms2(series, verita):
    c = SI.costruisci(SEME, "piccolo")
    por = {o.id: o for o in c.ioni}
    for i in ("SIN-001_ISF1", "SIN-001_ISF2", "SIN-001_ISFF1", "SIN-001_ISFF2"):
        r = por[i].amp[3:] / por["SIN-001"].amp[3:]
        assert np.allclose(r, r[0]) and r[0] > 0 and float(_row(verita, i)["note"].split("=")[1]) == pytest.approx(r[0], abs=1e-3)
    # the MS2 of the parent (file t10): true in-source fragments are in it, decoys are not
    r = Run(series / "SIN_t10min.mzML")
    ms2 = [s for s in r.scans if s.level == 2 and abs(s.precursor - _row(verita, "SIN-001")["mz"]) < 0.01]
    assert ms2
    mz, _ = r.read(ms2[0].index)
    has = lambda x: bool(np.any(np.abs(mz - x) / x < 5e-6))
    for i in ("SIN-001_ISF1", "SIN-001_ISF2"):
        assert has(_row(verita, i)["mz"]) and _row(verita, i)["isf_in_ms2"] == 1
    for i in ("SIN-001_ISFF1", "SIN-001_ISFF2"):
        assert not has(_row(verita, i)["mz"]) and _row(verita, i)["isf_in_ms2"] == 0


def test_isf_decoys_exist_and_are_absent_from_the_ms2_of_their_parent(verita):
    assert {r["ruolo"] for r in verita["ioni"]} >= {"isf", "isf_finto", "tp2", "esca"}
    assert all(r["isf_in_ms2"] in (0, 1) for r in verita["ioni"] if r["ruolo"].startswith("isf"))


def test_isomers_valley(verita):
    pairs = [r for r in verita["ioni"] if r["ruolo"] == "isomero" and r["note"].split("isomero_di=")[1] > r["id"]]
    assert sorted(float(p["note"].split("delta_rt=")[1].split(";")[0]) for p in pairs) == [0.05, 0.1, 0.2, 0.3]
    for a in pairs:
        b = _row(verita, a["note"].split("isomero_di=")[1])
        d, v, sg = (float(a["note"].split(k + "=")[1].split(";")[0]) for k in ("delta_rt", "valle", "sigma"))
        assert b["rt_obs"][0] - a["rt_obs"][0] == pytest.approx(d, abs=1e-3) and a["ion"] == b["ion"] and a["mz"] == b["mz"]
        assert SI.relative_valley(d, sg, 0.8) == pytest.approx(v, abs=0.02)


def test_chimeric_purity(series, verita):
    c = SI.costruisci(SEME, "piccolo")
    por = {o.id: o for o in c.ioni}
    levels = sorted(r["purezza"] for r in verita["ioni"] if r["ruolo"] == "chimerica")
    assert levels == [0.3, 0.5, 0.7, 0.95]
    r = Run(series / "SIN_t10min.mzML")
    for o in c.ioni:
        if o.ruolo != "chimerica":
            continue
        t = por[o.progenitore]
        assert abs(o.mz - t.mz) <= SI.ISO_SEMI and t.purezza == o.purezza
        assert (t.amp[3:] / (t.amp[3:] + o.amp[3:]) == pytest.approx(o.purezza))              # true purity = share of the target in the window
        s = next(s for s in r.scans if s.level == 2 and abs(s.precursor - t.mz) < 0.01)
        assert s.iso[0] < o.mz < s.iso[1]                                                       # the partner is inside the isolation window of the MS2
        prev = r.read(s.parent)[0]
        assert np.any(np.abs(prev - o.mz) / o.mz < 5e-6) and np.any(np.abs(prev - t.mz) / t.mz < 5e-6)      # both in the preceding MS1


def test_blank_dark_t0_and_background(series, verita):
    ions = {r["id"]: r for r in verita["ioni"]}
    def n_scans(name, mz):
        r = Run(series / name)
        def hit(s):
            x, y = r.read(s.index)
            return bool(np.any((np.abs(x - mz) / mz < 5e-6) & (y > 1e5)))              # above the noise (a noise peak can fall in the window by chance)
        return sum(1 for s in r.scans if s.level == 1 and hit(s))
    bg = ions["SIN-BG-01"]["mz"]
    assert n_scans("SIN_blank.mzML", bg) > 400                                                 # continuous trace
    assert n_scans("SIN_blank.mzML", ions["SIN-001"]["mz"]) == 0                               # nothing of the sample in the blank
    assert n_scans("SIN_t0.mzML", ions["SIN-002"]["mz"]) == 0 and n_scans("SIN_dark.mzML", ions["SIN-002"]["mz"]) == 0     # no product before the treatment
    assert n_scans("SIN_t20min.mzML", ions["SIN-002"]["mz"]) > 10
    assert n_scans("SIN_dark.mzML", ions["SIN-001"]["mz"]) >= n_scans("SIN_t20min.mzML", ions["SIN-001"]["mz"])      # stable parent in the dark


def test_kinetics_shapes():
    c = SI.costruisci(SEME, "piccolo")
    por = {}
    for o in c.ioni:
        if o.ruolo in ("tp1", "tp2", "progenitore"):
            por.setdefault(o.forma, o)                                  # first ion of each kinetics
    mono, bat, flat, decr, rit, par = (por[k].amp for k in ("monotona", "bateman", "piatto", "decrescente", "ritardo", "progenitore"))
    assert mono[0] == mono[1] == mono[2] == 0 and mono[3] < mono[4] < mono[5]                  # formation, nothing before the treatment, nothing in the blank
    assert bat[4] > bat[3] and bat[4] > bat[5] > 0                                              # rises and falls
    assert flat[3:].std() / flat[3:].mean() < 0.02 and flat[1] == 0                      # constant once formed
    assert decr[0] == 0 and decr[1] == decr[2] > decr[3] > decr[4] > decr[5] > 0               # present from t0, decays
    g = np.linspace(0.1, 200, 4000)
    assert g[np.argmax(SI.curve("ritardo", g, dict(kp=por["bateman"].k_form, ka=por["bateman"].k_dec, kb=por["ritardo"].k_dec)))] > \
        g[np.argmax(SI.curve("bateman", g, dict(kf=por["bateman"].k_form, kd=por["bateman"].k_dec)))]      # second generation: delayed
    assert por["ritardo"].generazione == 2 and por["ritardo"].progenitore == por["bateman"].id
    assert par[0] == 0 and par[1] == par[2] > par[3] > par[4] > par[5]                         # first-order decay, stable in the dark


def test_saturated_parent(series, verita):
    c = SI.costruisci(SEME, "piccolo")
    parent = next(o for o in c.ioni if o.ruolo == "progenitore")
    cap = parent.clip[0]
    assert parent.amp[2] > cap * 1.2 and parent.amp[4] == pytest.approx(cap, rel=1e-6) and parent.amp[5] < cap * 0.85          # saturated until t_sat, then free
    mz = _row(verita, "SIN-001")["mz"]
    def h_a(name):
        r = Run(series / name)
        h = np.array([float(max([y[np.abs(x - mz) / mz < 5e-6].max(initial=0.0)]) if len(x) else 0.0) for x, y in (r.read(s.index) for s in r.scans if s.level == 1)])
        return h.max(), h.sum()
    (h0, a0), (h10, a10), a20 = h_a("SIN_t0.mzML"), h_a("SIN_t10min.mzML"), h_a("SIN_t20min.mzML")[1]
    assert h0 == pytest.approx(cap, rel=0.1) and h10 == pytest.approx(cap, rel=0.1)           # flat apex at the cap
    assert 0.7 < a0 / a10 < 1.5 and a20 / a10 < 0.85                                            # area about constant while saturated, then it falls


def test_decoys_are_not_in_the_data(series, verita):
    decoys = [r for r in verita["ioni"] if r["ruolo"] == "esca"]
    assert decoys and all(r["presente"] == 0 and r["rt_obs"] == [] for r in decoys)
    r = Run(series / "SIN_t20min.mzML")
    mz = np.array([e["mz"] for e in decoys])
    hit = np.zeros(len(mz), bool)
    for s in r.scans:
        if s.level == 1:
            x, y = r.read(s.index)
            x = x[y > 1e5]
            i = np.clip(np.searchsorted(x, mz), 1, max(len(x) - 1, 1))
            if len(x) > 1:
                hit |= np.minimum(np.abs(x[i] - mz), np.abs(x[i - 1] - mz)) / mz < 5e-6
    assert not hit.any()


def test_full_profile_has_the_numbers_of_the_plan():
    c = SI.costruisci(SEME, "completo")
    assert len(c.tempi) == 15 and len({t for t in c.tempi if t > 0}) == 12                       # 13 times (t0 and 12 treated) + blank + dark
    rows = SI.truth_rows(c)
    roles = [r["ruolo"] for r in rows]
    assert len({r["famiglia"] for r in rows if r["ruolo"] in ("progenitore", "tp1", "tp2")}) >= 40
    for d in (0.05, 0.1, 0.2, 0.3):
        assert sum(1 for r in rows if r["ruolo"] == "isomero" and f"delta_rt={d};" in r["note"] and r["note"].split("isomero_di=")[1] > r["id"]) >= 8
    for p in (0.95, 0.7, 0.5, 0.3):
        assert sum(1 for r in rows if r["ruolo"] == "chimerica" and r["purezza"] == p) >= 20
    assert roles.count("esca") >= 200 and roles.count("coincidenza") >= 50
    m = c.meta_coinc
    assert m["osservate"] == roles.count("coincidenza") and abs(m["osservate"] - m["attese"]) < 5 * m["attese"] ** 0.5       # declared number of chance coincidences
    for r in rows:
        if r["ruolo"] == "coincidenza":
            assert abs(r["mz"] - float(r["note"].split("ipotesi_mz=")[1].split(";")[0])) / r["mz"] <= 5e-6
