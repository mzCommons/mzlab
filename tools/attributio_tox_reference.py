"""Reference stages of the Attributio port for the registry and regulatory-list rules (tox/, reglists/).

Tool only (never shipped in the site). Used by tools/attributio_reference.py, which passes its own helpers.
"""
from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SNAPSHOTS = ROOT / "tests/data/attributio/istantanee_sintetiche"
OUTPUT_TOX = ROOT / "tests/golden/attributio/tox"


def stage_tox_snapshots(dir_: Path, frame_rows):
    """The snapshot readers (registry, membership) on the synthetic snapshots; the aquatic columns of the registry are left out."""
    from attributio.chem import registry
    from attributio.reglists import schema
    registry.registry_path = lambda name="registry": dir_ / registry.FILES[name]
    aquatic = ("ghs_aquatic", "norman_pred_acute")
    reg = [{k: v for k, v in row.items() if k not in aquatic} for row in frame_rows(registry.load_registry())]
    return {"registry": reg, "membership": frame_rows(schema.read_membership(dir_ / "reglist_membership.csv"))}


def stage_tox_registry():
    """Pure registry rules: representative CID, synonyms, PubChemLite categories."""
    from attributio.chem import pubchem, pubchemlite
    props = {5: {"InChIKey": "AAAAAAAAAAAAAA-UHFFFAOYSA-N"}, 3: {"InChIKey": "AAAAAAAAAAAAAA-ABCDEFGHIJ-N"},
             7: {"InChIKey": "AAAAAAAAAAAAAA-ZZZZZZZZZZ-O"}, 9: {"InChIKey": "BBBBBBBBBBBBBB-ZZZZZZZZZZ-O"},
             2: {"InChIKey": "CCCCCCCCCCCCCC-QQQQQQQQQQ-M"}, 4: {"InChIKey": "CCCCCCCCCCCCCC-RRRRRRRRRR-L"}}
    reps = []
    for block, prefer in (("AAAAAAAAAAAAAA", None), ("AAAAAAAAAAAAAA", "AAAAAAAAAAAAAA-ABCDEFGHIJ-N"), ("BBBBBBBBBBBBBB", None),
                          ("CCCCCCCCCCCCCC", None), ("DDDDDDDDDDDDDD", None)):
        reps.append([block, prefer, pubchem.representative_cid(block, props, prefer)])
    syn = [["Foo", "DTXSID123", "DTXSID1234567", "50-00-0", "1234567-89-0", "12345678-90-1"], [], ["CAS 50-00-0", "7732-18-5"]]
    out = {"props": {str(k): v["InChIKey"] for k, v in props.items()}, "representative": reps,
           "synonyms": [[s, pubchem.dtxsid_from_synonyms(s), pubchem.cas_from_synonyms(s)] for s in syn]}
    rows = [{c: 0 for c in pubchemlite.CATEGORIES}, {**{c: "" for c in pubchemlite.CATEGORIES}, "AgroChemInfo": "3", "ToxicityInfo": "x", "KnownUse": "1"},
            {**{c: "0" for c in pubchemlite.CATEGORIES}, "FoodRelated": "0.5", "Identification": "12"}]
    out["categories"] = [[[r[c] for c in pubchemlite.CATEGORIES], pubchemlite.categories(r)] for r in rows]
    return out


def stage_tox_amenability():
    """LC-ESI amenability rules on hand cases (every branch of the decision list)."""
    from attributio.reglists import amenability as A
    nan = float("nan")
    C = [  # smiles, mono_mass, formula, charge, xlogp, skeleton
        ("", 100.0, "C5H5N", None, 1.0, "AAAAAAAAAAAAAA"), ("nan", 100.0, "C5H5N", None, 1.0, "AAAAAAAAAAAAAA"), (None, 100.0, "C5H5N", None, 1.0, ""),
        ("CBr", 93.9, "CH3Br", None, 1.2, "GZUXJHMPEANEGY"), ("C[n+]1ccc(cc1)-c1cc[n+](C)cc1", 186.1, "C12H14N2", 2, None, "INFDPOAKFNIJBF"),
        ("CCO", None, "C2H6O", None, 0.0, ""), ("CCO", 46.04, "C2H6O", None, 0.0, ""), ("C" * 120, 1700.0, "C120H242", None, 1.0, ""),
        ("O=O", 100.0, "O2", None, 0.0, ""), ("[Hg]C", 216.0, "CH3Hg", None, 1.0, ""), ("CC(=O)[O-].[Mn+2]", 200.0, "C2H3MnO2", None, -1.0, ""),
        ("CC(=O)Nc1ccc(O)cc1", 151.06, "C8H9NO2", None, 0.5, ""), ("CC(=O)Nc1ccc(O)cc1", 151.06, "C8H9NO2", 0, 0.5, ""),
        ("c1ccc(cc1)C(=O)[O-].[Na+]", 144.0, "C7H5O2Na", None, 1.0, ""), ("CC(=O)Nc1ccc(O)cc1.Cl", 187.0, "C8H10ClNO2", None, 0.5, ""),
        ("CCCCCCCCCCCCCCCC[N+](C)(C)C.[Cl-]", 284.3, "C19H42N.Cl", None, 6.0, ""), ("C[N+](C)(C)C", 74.1, "C4H12N", None, -3.0, ""),
        ("CCCCCCCCCCCCCCCC[N+](C)(C)C", 284.3, "C19H42N", None, 6.0, ""), ("c1ccccc1", 78.05, "C6H6", None, 2.1, ""), ("ClC(Cl)(Cl)C(Cl)(Cl)Cl", 233.8, "C2Cl6", None, 4.0, ""),
        ("CC", 30.0, "C2H6", None, 1.8, ""), ("CCCCCCCCCCCC", 170.2, "C12H26", None, 6.0, ""),
        ("OP(=O)(O)CNCC(=O)O", 169.0, "C3H8NO5P", None, -3.4, ""), ("NCC(=O)O", 75.03, "C2H5NO2", None, -3.2, ""), ("OCC(O)C(O)C(O)C(O)CO", 182.08, "C6H14O6", None, -3.1, ""),
        ("OC(=O)CC(O)(CC(=O)O)C(=O)O", 192.03, "C6H8O7", None, -1.7, ""), ("NC(CO)CO.OC(=O)C(F)(F)F", 205.0, "C5H8F3NO4", None, -2.5, ""),
        ("FC(F)(F)C(F)(F)C(F)(F)F", 200.0, "C6F14", None, 3.0, ""), ("CS(=O)(=O)N", 95.0, "CH5NO2S", -1, -0.5, ""), ("CC(=O)[O-]", 59.0, "C2H3O2", -1, -0.5, ""),
        ("CC[NH3+]", 46.0, "C2H8N", 1, 0.0, ""), ("CC[NH3+]", 246.0, "C2H8N", 1, 0.0, ""), ("OC(=O)CC.OC(=O)CCC", 164.0, "C7H12O4", None, 0.1, ""),
        ("c1ccccc1O", 94.04, "C6H6O", None, nan, ""), ("c1ccccc1O", 94.04, None, None, 1.5, ""), ("c1ccccc1O", 94.04, "", None, 1.5, ""), ("CN(C)C.Cl", 59.07, "C3H9N.ClH", None, 0.3, ""),
        ("CC(C)(C)N.[K+]", 73.1, "C4H11NK", None, 0.2, ""), ("CCN.[Mg+2]", 45.0, "C2H7NMg", None, 0.2, ""), ("CC[N+](C)(C)C.[Br-]", 102.0, "C5H14N.Br", None, 0.0, ""),
    ]
    return {"cases": [[c[0], None if c[1] is None else c[1], c[2], c[3], None if c[4] is None else (None if c[4] != c[4] else c[4]), c[5], list(A.lc_esi_amenable("n", c[0], c[1], c[2], c[3], c[4], c[5]))] for c in C]}


def stage_tox_b1(dir_: Path, frame_rows, load_tox):
    """B1 of the synthetic campaign against the invented membership table: inputs (identities, structures, list entries) and every output table."""
    import pandas as pd
    from attributio.chem import registry
    from attributio.reglists import catalog as K
    from attributio.reglists import identities as I
    from attributio.reglists import match as M
    from attributio.reglists.schema import read_membership
    registry.registry_path = lambda name="registry": dir_ / registry.FILES[name]
    C = load_tox()
    out = {}
    for window in (None, [100.0, 400.0]):
        C.cfg.setdefault("reglists", {})
        if window:
            C.cfg["reglists"]["mz_window"] = window
        else:
            C.cfg["reglists"].pop("mz_window", None)
        sites = C.matrix_sites(I.reglists_config(C)["matrix"])
        base, _feat, _n2nc = I.campaign_identities(C, sites)
        b = M.match_campaign(C, mem_path=dir_ / "reglist_membership.csv")
        mem = read_membership(dir_ / "reglist_membership.csv")
        subs = M.submatrices(C, sites)
        out["window" if window else "nowindow"] = {
            "window": window, "sites": sites, "submatrices": subs,
            "identities_in": frame_rows(base, ["nome_comune", "group", "best_level", *[f"in_{x}" for x in sites]]),
            "structures": frame_rows(b.structures), "membership": frame_rows(mem),
            "ident": frame_rows(b.ident.drop(columns=[c for c in b.ident.columns if c in ("raw", "is_anthro", "formula")])),
            "long": frame_rows(b.long), "summary": frame_rows(b.summary), "coverage": frame_rows(b.coverage), "lists": b.lists,
            "catalog": [[l, K.spec(l).label, K.group_of(l), K.spec(l).question] for l in b.lists]}
    from attributio.reglists import compare as CMP
    mp = dir_ / "reglist_membership.csv"
    b_all, b_h, b_w = (M.match_campaign(C, mem_path=mp, lists=l) for l in (None, ["HHP_PAN", "EU_PS_2026_805"], ["WHO_MIA", "EU_PS_2026_805"]))
    for tag, res in (("two", {"ALL": b_all, "H": b_h}), ("three", {"ALL": b_all, "H": b_h, "W": b_w}), ("one", {"W": b_w})):
        t, sm = CMP.cross_table(res)
        out["p3_" + tag] = {"campaigns": list(res), "table": frame_rows(t), "summary": frame_rows(sm)}
    out["ordered"] = [K.ordered(x) for x in (["WHO_MIA", "ZZ", "HHP_PAN", "AA", "WHO_MIA"], [], ["EU_PS_2013_39"])]
    return out


def stage_tox_schema(dir_: Path, frame_rows):
    """Schema A1 and the membership tables: read, normalise, collapse by first block, write, long and wide join tables."""
    import io
    import pandas as pd
    from attributio.reglists import schema as S
    raw = S.read_list(dir_ / "list_a1.csv")
    norm = S.normalise(raw)
    col = S.collapse_by_skeleton(raw)
    buf = io.StringIO()
    S.normalise(raw).sort_values(["inchikey_skeleton", "name"], kind="mergesort").to_csv(buf, sep=";", index=False)
    lists = {"HHP_PAN": col, "WHO_MIA": col.assign(list_id="WHO_MIA")}
    long = S.membership(lists, {"HHP_PAN": "pesticides", "WHO_MIA": "drugs"})
    wide = S.membership_wide(long, ["WHO_MIA", "EU_X"])
    mbuf = io.StringIO()
    long.to_csv(mbuf, sep=";", index=False)
    return {"read": frame_rows(raw), "normalised": frame_rows(norm), "collapsed": frame_rows(col), "written": buf.getvalue(),
            "long": frame_rows(long), "long_csv": mbuf.getvalue(), "wide": frame_rows(wide), "wide_columns": list(wide.columns)}


def _b2_environment(dir_: Path, frame_rows):
    """Invented features for B2/B3: the calibration of RT against logP, every adduct and class, the isolated adducts, the already identified suspects."""
    import numpy as np
    import pandas as pd
    from types import SimpleNamespace as NS
    from attributio.chem import registry
    from attributio.reglists import screen as SC
    registry.registry_path = lambda name="registry": dir_ / registry.FILES[name]
    P = 1.007276
    sites, sorbents = ["SiteA", "SiteB"], ["PA", "PE"]
    rows = []

    def add(pol, i, mz, rt, level=4, xlogp=None, formula="", a=1, b=0, pa=1, pe=0):
        rows.append({"_pol": pol, "_id": i, "mz": mz, "rt": rt, "level": level, "xlogp": xlogp, "formula": formula,
                     "in_SiteA": bool(a), "in_SiteB": bool(b), "any_PA": bool(pa), "any_PE": bool(pe)})
    noise = [0.2, -0.3, 0.4, -0.2, 0.1, -0.4, 0.3, -0.1]
    for n, (lp, e) in enumerate(zip([0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.5], noise)):
        add("POS", 101 + n, 500.1 + n, 2.0 * lp + 1.0 + e, level=2 + n % 2, xlogp=lp, formula="C20H30")
    add("POS", 109, 520.2, 20.0, level=3, xlogp=1.0)
    k, q, _, _ = SC.rt_model(pd.DataFrame(rows).assign(rt=lambda d: d["rt"].astype(float)))
    pred = lambda lp: k * lp + q
    add("POS", 1, 162.0793 + P + 0.0001, pred(1.5), formula="C9H10N2O", a=1, b=1, pa=1, pe=1)
    add("POS", 2, 162.0793 + 18.033823, pred(1.5) + 0.05, a=1)
    add("POS", 10, 162.0793 + 22.989218, pred(1.5) + 0.5, formula="C9H10N2O", b=1)
    add("POS", 3, 110.0368 + P, pred(2.1) + 5.0, formula="C6H6O2", pa=0, pe=1)
    add("POS", 4, 110.0368 + P + 0.0003, pred(2.1) + 0.1, pa=0, pe=0)
    add("POS", 5, 178.0783 + P, pred(4.5), level=3, formula="C14H10")
    add("NEG", 6, 132.0575 - P, pred(2.0) + 4.0, formula="C9H8O")
    add("NEG", 7, 132.0575 + 34.969402, pred(2.0) - 6.0)
    add("POS", 8, 112.0080 + P, pred(3.0), formula="C6H4Cl")
    add("POS", 9, 161.9139 + 22.989218, pred(1.0))
    add("POS", 11, 162.0793 + P + 0.01, pred(1.5))
    feat = pd.DataFrame(rows)
    info = {("POS", i): (i not in (4, 11), "2/3" if i == 3 else "0") for i in range(1, 12) if i != 9}
    info.update({("NEG", 6): (True, "1/3"), ("NEG", 7): (True, "0")})
    ann = {("POS", 5): "Other compound"}
    SC.ms2_and_blank = lambda C, s: info
    SC._annotated = lambda C, f, b1: ann
    import attributio.annotate as AN
    AN.load_annotations_cached = lambda C, s, verbose=False: feat
    structures = pd.DataFrame({"nome_comune": ["Fictazine", "Betamine", "Betamine"], "first_block": ["IIIIIIIIIIIIII", "BBBBBBBBBBBBBB", None]})
    b1 = NS(sites=sites, structures=structures)
    C = NS(id="synthetic", sorbents=sorbents)
    out = {"sites": sites, "sorbents": sorbents,
           "features": frame_rows(feat), "info": [[p, i, bool(m), b] for (p, i), (m, b) in info.items()],
           "annotated": [[p, i, n] for (p, i), n in ann.items()], "structures": frame_rows(structures), "cases": []}
    return SC, C, b1, out


B2_CASES = (([100.0, 400.0], ["HHP_PAN", "WHO_MIA", "EU_PS_2026_805"], {"PA": "HLB"}), (None, ["WHO_MIA"], {}))


def stage_tox_b2(dir_: Path, frame_rows):
    """B2 on the invented features, with and without the MS1 window."""
    SC, C, b1, out = _b2_environment(dir_, frame_rows)
    for window, lists, labels in B2_CASES:
        cfg = {"b2_lists": lists, "mz_window": window, "sorbent_labels": labels}
        SC.reglists_config = lambda C, _c=cfg: _c
        b = SC.screen_campaign(C, b1, mem_path=dir_ / "b2_membership.csv")
        assert "Crippen" not in set(b.suspects["logp_source"]), (b.suspects[["name", "logp_source"]], "Crippen logP is not ported")
        out["cases"].append({"cfg": cfg, "suspects": frame_rows(b.suspects), "already": frame_rows(b.already), "hits": frame_rows(b.hits),
                             "summary": frame_rows(b.summary), "rt_model": list(b.rt_model), "lists": b.lists,
                             "method": SC.method_lines(b, window)})
    out["m2"] = [[f, SC.m2_ratio(f)] for f in ["C6H5Cl", "C2H2Cl2Br", "C4H3BrS2", "C5H5N", "CSi", "NaCl", "C3H8Sn", "Cl10"]]
    return out


def stage_tox_b3(dir_: Path, frame_rows):
    """B3 on the B2 candidates: SIRIUS tables (B3 export for POS, the campaign's top-1 for NEG), a MetFrag summary and the chemist's decisions."""
    import tempfile
    import pandas as pd
    from types import SimpleNamespace as NS
    from attributio.reglists import confirm as CF
    SC, C, b1, out = _b2_environment(dir_, frame_rows)
    window, lists, labels = B2_CASES[0]
    cfg = {"b2_lists": lists, "mz_window": window, "sorbent_labels": labels}
    SC.reglists_config = lambda C, _c=cfg: _c
    b2 = SC.screen_campaign(C, b1, mem_path=dir_ / "b2_membership.csv")
    st = [{"mappingFeatureId": 1, "structurePerIdRank": 1, "InChIkey2D": "AAAAAAAAAAAAAA", "name": "Alphazol", "ConfidenceScoreApproximate": 0.9},
          {"mappingFeatureId": 8, "structurePerIdRank": 3, "InChIkey2D": "MMMMMMMMMMMMMM", "name": "Other", "ConfidenceScoreApproximate": 0.3},
          {"mappingFeatureId": 8, "structurePerIdRank": 1, "InChIkey2D": "ZZZZZZZZZZZZZZ", "name": "Other", "ConfidenceScoreApproximate": 0.3},
          {"mappingFeatureId": 2, "structurePerIdRank": 7, "InChIkey2D": "AAAAAAAAAAAAAA", "name": "Alphazol", "ConfidenceScoreApproximate": 0.1},
          {"mappingFeatureId": 2, "structurePerIdRank": 1, "InChIkey2D": "ZZZZZZZZZZZZZZ", "name": "Other", "ConfidenceScoreApproximate": 0.1},
          {"mappingFeatureId": 10, "structurePerIdRank": 2, "InChIkey2D": "AAAAAAAAAAAAAA", "name": "Alphazol", "ConfidenceScoreApproximate": 0.5},
          {"mappingFeatureId": 10, "structurePerIdRank": 1, "InChIkey2D": "ZZZZZZZZZZZZZZ", "name": "Other", "ConfidenceScoreApproximate": 0.5},
          {"mappingFeatureId": 3, "structurePerIdRank": 1, "InChIkey2D": "DDDDDDDDDDDDDD", "name": "Deltacide", "ConfidenceScoreApproximate": 0.7}]
    fo = [{"mappingFeatureId": 1, "formulaRank": 1, "molecularFormula": "C9H10N2O"}, {"mappingFeatureId": 8, "formulaRank": 1, "molecularFormula": "C6H5ClO"},
          {"mappingFeatureId": 8, "formulaRank": 2, "molecularFormula": "ClC6H5"}, {"mappingFeatureId": 10, "formulaRank": 1, "molecularFormula": "N2OC9H10"},
          {"mappingFeatureId": 3, "formulaRank": 1, "molecularFormula": "C6H6O2"}]
    sm = [{"mappingFeatureId": 1, "InChIkey2D": "AAAAAAAAAAAAAA", "similarity": 0.85, "sharedPeaks": 8, "analogHit": "false"},
          {"mappingFeatureId": 1, "InChIkey2D": "AAAAAAAAAAAAAA", "similarity": 0.75, "sharedPeaks": 12, "analogHit": "False"},
          {"mappingFeatureId": 2, "InChIkey2D": "AAAAAAAAAAAAAA", "similarity": 0.9, "sharedPeaks": 9, "analogHit": "true"},
          {"mappingFeatureId": 3, "InChIkey2D": "DDDDDDDDDDDDDD", "similarity": 0.8, "sharedPeaks": 5, "analogHit": "false"}]
    neg = {"structure_identifications": pd.DataFrame([{"_id": 6, "InChIkey2D": "KKKKKKKKKKKKKK", "name": "Standard A"}]),
           "formula_identifications": pd.DataFrame([{"_id": 6, "molecularFormula": "C9H8O"}])}
    tables = {"structure_identifications_top-5.tsv": pd.DataFrame(st), "formula_identifications_top-5.tsv": pd.DataFrame(fo),
              "spectral_matches_top-5.tsv": pd.DataFrame(sm)}
    metfrag = [{"pol": "POS", "fid": 8, "adduct": "[M+H]+", "suspect": "Chloroxen", "mf_rank": 2, "expl": 5, "npk": 7, "n_cand": 40}]
    decisions = [{"suspect": "Alphazol", "polarity": "", "feature_id": "", "verdetto": "respinto", "nota": "general", "decided_on": "2026-10-01", "decided_by": "fc"},
                 {"suspect": "Alphazol", "polarity": "POS", "feature_id": "10", "verdetto": "Livello 3 con riserva", "nota": "RT anchor",
                  "decided_on": "2026-10-02", "decided_by": "fc"},
                 {"suspect": "Deltacide", "polarity": "NEG", "feature_id": "", "verdetto": "rejected", "nota": "wrong polarity", "decided_on": "", "decided_by": ""}]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        (tmp / "metfrag").mkdir()
        pd.DataFrame(metfrag).to_csv(tmp / "metfrag" / "metfrag_summary.csv", sep=";", index=False)
        pd.DataFrame(decisions).to_csv(tmp / "dec.csv", sep=";", index=False)
        CF.b3_dir = lambda C: tmp
        CF.decisions_path = lambda C: tmp / "dec.csv"
        CF._b3_exports = lambda C, pol: (Path("synthetic"), "B3 v2") if pol == "POS" else (None, "")
        CF._read_tsv = lambda d, names: tables.get(names[0], pd.DataFrame())
        C.load_sirius = lambda table, pol, missing_ok=False: neg.get(table, pd.DataFrame()) if pol == "NEG" else pd.DataFrame()
        ev, info = CF.evaluate(C, b2)
    acc = CF.accepted(ev)
    return {"hits": frame_rows(b2.hits), "sirius": {"POS": {"kind": "B3 v2", "structures": st, "formulas": fo, "matches": sm},
                                                     "NEG": {"kind": info["sirius"]["NEG"], "structures": frame_rows(neg["structure_identifications"]),
                                                             "formulas": frame_rows(neg["formula_identifications"]), "matches": []}},
            "metfrag": metfrag, "decisions": decisions, "rows": frame_rows(ev), "info": info,
            "accepted": [[r["suspect"], r["polarity"], int(r["feature_id"])] for _, r in acc.iterrows()], "method": CF.METHOD,
            "formulas": [[f, CF.parse_formula(f)] for f in ["C9H10N2O", "N2OC9H10", "ClC6H5", "C6H5Cl", "Cl10", "", "H2O", "NaCl", "CSi"]]}


def tox_stages(frame_rows, write, load_tox) -> dict:
    """The stage table: name -> function writing its golden file."""
    return {
        "tox-istantanee": lambda: write(OUTPUT_TOX, "istantanee.json", stage_tox_snapshots(SNAPSHOTS, frame_rows)),
        "tox-amenabilita": lambda: write(OUTPUT_TOX, "amenabilita.json", stage_tox_amenability()),
        "tox-schema": lambda: write(OUTPUT_TOX, "schema.json", stage_tox_schema(SNAPSHOTS, frame_rows)),
        "tox-b2": lambda: write(OUTPUT_TOX, "b2.json", stage_tox_b2(SNAPSHOTS, frame_rows)),
        "tox-b3": lambda: write(OUTPUT_TOX, "b3.json", stage_tox_b3(SNAPSHOTS, frame_rows)),
        "tox-b1": lambda: write(OUTPUT_TOX, "b1.json", stage_tox_b1(SNAPSHOTS, frame_rows, load_tox)),
        "tox-registro": lambda: write(OUTPUT_TOX, "registro.json", stage_tox_registry()),
    }
