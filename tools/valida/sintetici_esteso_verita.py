"""Truth `verita_tp/1` of the extended synthetic series V1X (schema in the private data repository, studio/validazione/VERITA_TP_schema.md) and the manifest.

Written next to verita.csv / verita.json by tools/valida/sintetici_identita.py when the profile is extended:
- `verita_tp.json`: dataset D-V1X, `parent`, `progenitori_alogenati`, `tps` (one entry per product, one per group of isomers), `righe_isomeri`, `ereditati`, `esche`,
  `metriche_attese` (counted from the model; the tests count again from the file). A file over 25 KB moves its largest lists to `righe_esterne.json`.
- `manifest.json`: seed, profile, parameters, SHA-256 of every other file.
The rows are read from the ions of the model (`c.ioni`) and from the side data of the extension (`c.vx`)."""
from __future__ import annotations

import hashlib
import json
from collections import Counter
from pathlib import Path

from mzlab.chem import elements as E
from valida.sintetici_esteso import REGOLE, chiave, delta_text
from valida.sintetici_identita import relative_valley

LIMIT = 25_000
TYPES = {"isf": "isf", "addotto": "addotto", "isotopo": "isotopologo", "dimero": "dimero"}
TP_ROLES = ("tp1", "tp2", "tp3")
FWHM = 2.3548200450309493


def delta_ions(o, pred) -> dict:
    f = dict(E.parse_formula(o.ion))
    for e, n in E.parse_formula(pred.ion).items():
        f[e] = f.get(e, 0) - n
    return {e: n for e, n in f.items() if n}


def halogens_of(o) -> list:
    f = E.parse_formula(o.ion)
    return sorted(sum(([e] * f[e] for e in ("Br", "Cl") if e in f), []))


def class_of(delta: dict) -> str | None:
    return next((cl for cl, d in REGOLE if chiave(d) == chiave(delta)), None)


def row_tp(c, o, per_id: dict, main) -> dict:
    """One product: change from the ion it forms from, generation, route and the side data of the extension."""
    st = c.vx.meta.get(o.id, {})
    pred = per_id.get(o.progenitore, main)
    d = delta_ions(o, pred)
    return {"id": o.id, "mz": round(o.mz, 6), "ion": o.ion, "rt_obs": [round(o.rt, 4)], "change": delta_text(d), "delta_formula": delta_text(d), "gen_attesa": o.generazione,
            "pred_atteso": "parent" if pred is main else pred.id, "gen_origine": "costruita", "region": None, "loc_test": False, "level": 4,
            "rilevabile": bool(o.amp.max() >= 1e6), "classe": st.get("classe") or class_of(d), "via": st.get("via", "regola" if class_of(d) else "non_in_tabella"),
            "alogeni": halogens_of(o), "forma": o.forma, "t_max": st.get("t_max"), "catena": st.get("catena"), "delta_totale": st.get("delta_totale"),
            "raggiungibile_2_passi": st.get("raggiungibile"), "debole": bool(st.get("debole", False)), "isf_di": st.get("isf_di")}


def isomer_rows(c) -> tuple[list, list]:
    """(rows of the isomers, one product entry per group). The id of a member is `<nominal m/z>-A/B/C`; a nominal m/z met again gets `~n` after the number."""
    groups: dict[str, list] = {}
    for o in c.ioni:
        if o.ruolo == "isomero":
            groups.setdefault(o.famiglia, []).append(o)
    rows, products, seen = [], [], Counter()
    for fam, mem in groups.items():
        mem.sort(key=lambda o: o.rt)
        nom = int(round(mem[0].mz))
        seen[nom] += 1
        base = f"{nom}" if seen[nom] == 1 else f"{nom}~{seen[nom]}"
        d = round(mem[1].rt - mem[0].rt, 4)
        sep = relative_valley(d, mem[0].sg, 0.8) < 0.98
        for k, o in enumerate(mem):
            rows.append({"id": f"{base}-{'ABC'[k]}", "gruppo": base, "mz": round(o.mz, 6), "ion": o.ion, "rt_obs": round(o.rt, 4), "regione": None, "rt_separabile": d,
                          "separabile_atteso": sep, "fwhm": round(o.sg * FWHM, 4), "origine": o.id, "note": ""})
        products.append((mem[0], base, d))
    return rows, products


def inherited(c) -> list:
    """Isotopologues, adducts, dimers and true in-source fragments of the progenitor and of the products."""
    st, per_id, out = c.vx, {o.id: o for o in c.ioni}, []
    for o in c.ioni:
        if o.ruolo not in TYPES or o.forma == "isf_variabile" and o.id not in st.ere:
            continue
        parent = per_id.get(o.progenitore)
        extra = st.ere.get(o.id, {})
        note = dict(p.split("=", 1) for p in o.note.split(";") if "=" in p)
        out.append({"id": o.id, "tipo": TYPES[o.ruolo], "ereditato": True, "mz": round(o.mz, 6), "ion": o.ion, "delta": delta_text(delta_ions(o, parent)) if parent and o.ion else None,
                    "rt_atteso": [round(o.rt, 4)], "rapporto_costante": extra.get("rapporto_costante", True), "coeluisce_con_tp": extra.get("coeluisce_con_tp"),
                    "rel_atteso": float(note["ratio"]) if "ratio" in note else float(note["rel"]) if "rel" in note else None,
                    "padre": "parent" if parent is not None and parent.ruolo == "progenitore" else o.progenitore, **{k: v for k, v in extra.items() if k not in ("rapporto_costante", "coeluisce_con_tp")}})
    return out


def contatori(c) -> dict:
    """The numbers the tests assert, counted from the ions of the model."""
    st = c.vx
    gen = Counter(o.generazione for o in c.ioni if o.ruolo in TP_ROLES)
    gen[1] += len({o.famiglia for o in c.ioni if o.ruolo == "isomero"})
    iso = Counter()
    for fam in {o.famiglia for o in c.ioni if o.ruolo == "isomero"}:
        mem = sorted((o for o in c.ioni if o.ruolo == "isomero" and o.famiglia == fam), key=lambda o: o.rt)
        iso[f"{round(mem[1].rt - mem[0].rt, 4):g}"] += 1
    return {"tps_per_generazione": {str(g): n for g, n in sorted(gen.items())}, "catene": {"lunghezza_2": st.cont["catene2"], "lunghezza_3": st.cont["catene3"]},
            "isf_tp": {"costanti": st.cont["isf_costanti"], "variabili": st.cont["isf_variabili"], "travestiti": st.cont["travestiti"]},
            "isomeri_per_delta_rt": dict(sorted(iso.items(), key=lambda kv: float(kv[0]))),
            "alogenati": {"progenitori": {k[5:]: v for k, v in sorted(st.cont.items()) if k.startswith("alog_")},
                          "dealogenati": {k[7:]: v for k, v in sorted(st.cont.items()) if k.startswith("dealog_")}}}


def document(c, seme: int, profilo: str, budget_mb: float) -> dict:
    per_id = {o.id: o for o in c.ioni}
    main = next(o for o in c.ioni if o.ruolo == "progenitore")
    rows_iso, groups = isomer_rows(c)
    tps = [row_tp(c, o, per_id, main) for o in c.ioni if o.ruolo in TP_ROLES and o.amp is not None]
    for m, base, d in groups:
        r = row_tp(c, m, per_id, main)
        r.update(id=base, rt_obs=sorted(round(x.rt, 4) for x in c.ioni if x.ruolo == "isomero" and x.famiglia == m.famiglia), isomeri=base)
        tps.append(r)
    decoys = [{"mz": round(o.mz, 6), "rt": round(per_id[o.progenitore].rt, 4)} for o in c.ioni if o.ruolo == "esca"]
    alog = [{"id": o.id, "ion": o.ion, "mz": round(o.mz, 6), "rt_obs": round(o.rt, 4), "formula_neutra": E.fmt(c.vx.neutre[o.id]), "alogeni": c.vx.meta[o.id]["alogeni"]}
            for o in c.ioni if o.ruolo == "progenitore_alog"]
    return {"schema": "verita_tp/1", "dataset": "D-V1X", "stato": "verita", "polarita": "+", "adotto_ref": "[M+H]+",
            "parent": {"id": main.id, "nome": None, "smiles": None, "ion": main.ion, "mz": round(main.mz, 6), "rt_obs": round(main.rt, 4),
                       "formula_neutra": E.fmt(c.formule[0]), "alogeni": [], "regioni": []},
            "progenitori_alogenati": alog, "tps": tps, "righe_isomeri": rows_iso, "ereditati": inherited(c), "esche": decoys, "regole_ref": "regole_tp/3@photocatalysis",
            "metriche_attese": contatori(c), "meta": {"seme": seme, "profilo": profilo, "budget_mb": budget_mb, "parametri": c.vx.P},
            "note": "Synthetic: invented molecules and numbers. `tps` has one entry per product and one per isomer group (id = nominal number); `isf_di` = the product coelutes with the ISF of that compound; "
                    "`raggiungibile_2_passi` = the total change from the parent is one or two rules of the table (false: the observed network is needed); no rate measurement."}


def dividi(d: dict) -> tuple[dict, dict]:
    """Moves the largest lists to the external file until the document is at most LIMITE bytes."""
    est = {}
    while len(json.dumps(d, ensure_ascii=False, indent=1).encode()) > LIMIT:
        k = max((k for k in ("esche", "ereditati", "tps", "righe_isomeri") if isinstance(d[k], list)), key=lambda k: len(json.dumps(d[k])), default=None)
        if k is None:
            break
        est[k] = d[k]
        d[k] = "righe_esterne"
    return d, est


def scrivi(out: Path, c, seme: int, profilo: str) -> None:
    mzml = sorted(out.glob("*.mzML"))
    budget = round(sum(p.stat().st_size for p in mzml) / 1e6, 1)
    d, est = dividi(document(c, seme, profilo, budget))
    (out / "verita_tp.json").write_text(json.dumps(d, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    if est:
        (out / "righe_esterne.json").write_text(json.dumps(est, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    files = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(out.iterdir()) if p.is_file() and p.name != "manifest.json"}
    (out / "manifest.json").write_text(json.dumps({"seme": seme, "profilo": profilo, "parametri": c.vx.P, "sha256": files}, indent=1, sort_keys=True) + "\n", encoding="utf-8")
