"""A polymer as the molecule of the products search (`flow auto --tp ... --tp-n`, #9298), on invented files: the unit C2H3Cl with chains of n 3 to 8 and two pairs of end groups, one chain
left out of the file, random ions beside them. The run has no `tp.link` (the polymer is a solid), finds the chains that are in the files and ends with the full table and no chain when none
is. The numbers are invented; nothing here is real data."""
import csv
import json
import math
from pathlib import Path

import numpy as np
import pytest
from cargo_util import cli, run
from dati_sintetici import _arr, _cvp, _hr_head, _U_MZ

ROOT = Path(__file__).resolve().parents[1]
MASS = {"C": 12.0, "H": 1.00782503207, "O": 15.99491461956, "Cl": 34.96885268}
PROTON = 1.007276466812
UNIT = {"C": 2, "H": 3, "Cl": 1}
ENDS = {"H/OH": {"H": 2, "O": 1}, "H/acid": {"O": 2}}     # both ends together: H and OH, H and the acid that a cut and oxidation leave
GONE = (5, "H/OH")                                         # the chain the files do not have


def mz_of(n, ends):
    f = {e: k * n for e, k in UNIT.items()}
    for e, k in ENDS[ends].items():
        f[e] = f.get(e, 0) + k
    return sum(MASS[e] * k for e, k in f.items()) + PROTON, f["Cl"]


def write(path, ions, seed, random_ions):
    """One MS1 file of an Orbitrap: 400 scans, baseline noise, `ions` (m/z, RT, height, Cl count) with their isotopes, and `random_ions` persistent ions of any mass and time."""
    rng = np.random.default_rng(seed)
    rand = [(rng.uniform(150, 900), rng.uniform(1, 19), rng.uniform(2e5, 2e6), 0) for _ in range(random_ions)]
    specs = []
    for i, rt in enumerate(np.linspace(0.5, 20.0, 400)):
        mz, it = list(rng.uniform(100, 900, 120)), list(rng.lognormal(math.log(8e3), 0.7, 120))
        for m, c, a, cl in ions + rand:
            v = a * math.exp(-0.5 * ((rt - c) / 0.07) ** 2) * rng.normal(1, 0.03)
            if v < 2e3:
                continue
            for d, r in [(0.0, 1.0), (1.00335, 0.13)] + ([(1.99705, 0.32 * cl)] if cl else []):
                mz.append((m + d) * (1 + rng.normal(0, 0.8e-6)))
                it.append(v * r)
        o = np.argsort(mz)
        mz, it = np.array(mz)[o], np.array(it)[o]
        b = int(np.argmax(it))
        specs.append(f'<spectrum index="{i}" id="controllerType=0 controllerNumber=1 scan={i + 1}" defaultArrayLength="{len(mz)}">'
                     + _cvp("MS:1000579", "MS1 spectrum") + _cvp("MS:1000511", "ms level", 1) + _cvp("MS:1000130", "positive scan") + _cvp("MS:1000127", "centroid spectrum")
                     + _cvp("MS:1000504", "base peak m/z", f"{mz[b]:.6f}", _U_MZ) + _cvp("MS:1000505", "base peak intensity", f"{it[b]:.6g}") + _cvp("MS:1000285", "total ion current", f"{it.sum():.6g}")
                     + f'<scanList count="1">{_cvp("MS:1000795", "no combination")}<scan>'
                     + _cvp("MS:1000016", "scan start time", f"{rt:.6f}", ' unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"')
                     + _cvp("MS:1000512", "filter string", "FTMS + p ESI Full ms [100.0000-900.0000]") + _cvp("MS:1000800", "mass resolving power", 45000)
                     + '<scanWindowList count="1"><scanWindow>' + _cvp("MS:1000501", "scan window lower limit", 100.0, _U_MZ) + _cvp("MS:1000500", "scan window upper limit", 900.0, _U_MZ)
                     + '</scanWindow></scanWindowList></scan></scanList><binaryDataArrayList count="2">'
                     + _arr("MS:1000514", "m/z array", mz) + _arr("MS:1000515", "intensity array", it) + "</binaryDataArrayList></spectrum>")
    path.write_text(_hr_head("exploris", False, path.stem) + f'<spectrumList count="{len(specs)}">' + "".join(specs) + "</spectrumList></run></mzML>", encoding="utf-8")


def chains():
    """(n, ends) -> (m/z, RT, height, Cl) of the chains of the file; the two series elute in the order of n."""
    out = {}
    for n in range(3, 9):
        for ends, t0, step in (("H/OH", 3.0, 1.5), ("H/acid", 2.0, 1.3)):
            if (n, ends) != GONE:
                m, cl = mz_of(n, ends)
                out[(n, ends)] = (m, t0 + step * n, 5e6, cl)
    return out


def worked(tmp, with_chains, random_ions):
    data = tmp / "data"
    data.mkdir()
    write(data / "P_t0.mzML", [], 1, 0)
    write(data / "P_t30.mzML", list(chains().values()) if with_chains else [], 2, random_ions)
    plans = tmp / "plans"
    cli("flow", "auto", str(data / "P_t0.mzML"), str(data / "P_t30.mzML"), "--file-time", "P_t0.mzML=0", "--file-time", "P_t30.mzML=30", "--tp", "Polyx", "--tp-unit", "C2H3Cl",
        "--tp-n", "3-8", "--tp-ends", "H/OH;H/acid", "--tp-loss", "HCl:1", "--out", str(plans))
    out = tmp / "out"
    cli("flow", "run", str(plans / "g1" / "mzflow.json"), "--in", str(plans / "g1"), str(data), "--out", str(out))
    return out


def measured(out):
    """For each chain of the registry the ion it is searched as and whether `quant.targets` found it in the file with the chains (an area over 1e6)."""
    reg = json.loads((out / "tpg.json").read_text(encoding="utf-8"))
    ids = {round(float(r["mz"]), 4): r["id"] for r in csv.DictReader((out / "tpu.csv").open(encoding="utf-8"))}
    area = {(r["file"], r["id"]): float(r["area"] or 0) for r in csv.DictReader((out / "tpq.csv").open(encoding="utf-8"))}
    found = {}
    for h in reg["hypotheses"]:
        # a chain whose formula a product of another chain also has shares its row: it is named in `alternatives`
        names = [h["label"]] + [a.split(" (", 1)[1][:-1] for a in h.get("alternatives", [])]
        tid = next((i for m, i in ids.items() if abs(m - h["mz"]) < 0.01), None)
        for name in (n for n in names if " > " not in n):
            found[name] = tid is not None and area.get(("P_t30.mzML", tid), 0) > 1e6
    return reg, found


@pytest.fixture(scope="module")
def with_chains(tmp_path_factory):
    return worked(tmp_path_factory.mktemp("with"), True, 40)


def test_the_chains_in_the_files_are_found_and_the_one_left_out_is_not(with_chains):
    reg, found = measured(with_chains)
    want = {f"Polyx n={n} ({ends.replace('/', ', ')})" for n in range(3, 9) for ends in ENDS} - {"Polyx n=5 (H, OH)"}
    assert {k for k, v in found.items() if v and "\u2212" not in k} == want
    assert found["Polyx n=5 (H, OH)"] is False
    # 6 lengths, 2 pairs of ends, no loss or one HCl
    assert reg["generations"]["chains"] == 24 and reg["generations"]["chains_cut"] == 0


def test_the_hydrochloric_acid_lost_shows_in_the_name_and_the_formula(with_chains):
    reg, _ = measured(with_chains)
    lost = next(h for h in reg["hypotheses"] if h["label"] == "Polyx n=4 (H, OH) \u2212HCl")
    assert lost["formula"] == "C8H13Cl3O"
    # a product of the rules from that chain keeps the chain and its loss in its name
    assert any(h["label"].startswith("Polyx n=4 (H, OH) \u2212HCl > ") for h in reg["hypotheses"])


def table(out):
    return json.loads((out / "tpm.json").read_text(encoding="utf-8"))


def test_the_table_names_each_chain_with_its_length_ends_reaction_and_area_per_file(with_chains):
    doc = table(with_chains)
    assert doc["files"] == ["P_t0.mzML", "P_t30.mzML"] and doc["counts"]["signals"] == 11
    chain = {(r["n"], r["ends"]): r for r in doc["rows"] if not r["reaction"] and not r["loss"]}
    assert {k for k, r in chain.items() if r["state"] == "hit"} == {(n, e.replace("/", ", ")) for n in range(3, 9) for e in ENDS} - {(5, "H, OH")}
    r = chain[(4, "H, acid")]
    assert r["files"][0]["state"] == "absent" and r["files"][1]["area"] > 1e6
    # the row of the feature table with the same signal, where the page shows the chain
    assert r["feature"] and "feature" not in chain[(5, "H, OH")]
    rows = list(csv.DictReader((with_chains / "tpm.csv").open(encoding="utf-8")))
    assert len(rows) == len(doc["rows"]) == doc["counts"]["rows"] and "datafile:P_t30.mzML:area" in rows[0]


def test_only_the_two_series_of_the_file_have_signals_of_their_own(with_chains):
    series = table(with_chains)["series"]
    own = [(s["ends"], s["loss"], s["reaction"], s["present"], s["expected"]) for s in series if s["own"]]
    assert own == [("H, acid", "", "", 6, 6), ("H, OH", "", "", 5, 6)]
    assert next(s for s in series if s["ends"] == "H, OH" and s["own"])["missing"] == [5]
    # the others read the same signals under another name (a chain less one unit is a product of the chain), and say so
    assert all(s["own"] == 0 and s["reaction"] for s in series[2:])


def test_no_parent_row_is_asked_for_and_no_decay_is_drawn(with_chains):
    plan = json.loads((with_chains / "plan.json").read_text(encoding="utf-8"))
    steps = {s["id"] for s in plan["steps"]}
    assert {"tpg", "tps", "tpu", "tpq", "tpm"} <= steps and not steps & {"tpl", "tpf", "tpn", "tpd", "tpp", "tpk"}


def test_the_same_files_without_any_chain_end_with_the_full_table_and_no_chain(tmp_path):
    out = worked(tmp_path, False, 0)
    assert (out / "gap.mzfeat").stat().st_size > 0 and (out / "tpq.csv").exists()
    _, found = measured(out)
    assert found and not any(found.values())
    doc = table(out)
    assert doc["counts"]["hits"] == 0 and doc["series"] == [] and doc["counts"]["rows"] > 100


def test_a_length_that_cannot_be_read_stops_with_its_text(tmp_path):
    f = tmp_path / "a.mzML"
    write(f, [], 1, 0)
    with pytest.raises(Exception) as e:
        cli("flow", "auto", str(f), "--tp", "*CC*", "--tp-n", "8-3")
    assert "8-3" in str(e.value)
