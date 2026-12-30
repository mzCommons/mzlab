"""Independent reference for `mzlab_core::peptide` (crates/mzlab-core/src/peptide/tests.rs), made with Pyteomics and a Unimod file, not with mzLab code.
Usage: python3 tools/peptide_reference.py UNIMOD.xml [OUT.json]
It needs `pip install pyteomics lxml` and the Unimod XML (unimod.org, or share/OpenMS/CHEMISTRY/unimod.xml of OpenMS). It first checks every row of
crates/mzlab-core/src/peptide/mods.rs against Unimod (name, formula, sites, neutral losses), then writes the masses and the fragments of CASES to
tests/data/peptide/reference.json. The sequences are invented. CI reads only the JSON file."""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SERIES = {"a": "a", "b": "b", "c": "c", "x": "x", "y": "y", "z": "z", "z.": "z-dot", "z'": "z+2"}
# text, then for each form its residues and its modifications as (site, Unimod name or formula); a site is a residue from 0, "N" or "C"
CASES = [
    ("ACDEFGHIK", [("ACDEFGHIK", [])]),
    ("LMNPQRSTVWYU", [("LMNPQRSTVWYU", [])]),
    ("JOK", [("LOK", [])]),
    ("<[Carbamidomethyl]@C>AC[Oxidation]DCK", [("ACDCK", [(1, "Oxidation"), (1, "Carbamidomethyl"), (3, "Carbamidomethyl")])]),
    ("[Acetyl]-EM[Oxidation]EVS[Phospho]PEK-[Amidated]", [("EMEVSPEK", [("N", "Acetyl"), (1, "Oxidation"), (4, "Phospho"), ("C", "Amidated")])]),
    ("<[TMT6plex]@K,N-term>GASK", [("GASK", [("N", "TMT6plex"), (3, "TMT6plex")])]),
    ("[Phospho]?ASGTK", [("ASGTK", [(1, "Phospho")]), ("ASGTK", [(3, "Phospho")])]),
    ("AT[#g1]GS[Phospho#g1]K", [("ATGSK", [(1, "Phospho")]), ("ATGSK", [(3, "Phospho")])]),
    ("ABK", [("ADK", []), ("ANK", [])]),
    ("[Gln->pyro-Glu]?QVK[Label:13C(6)15N(2)]", [("QVK", [(0, "Gln->pyro-Glu"), (2, "Label:13C(6)15N(2)")])]),
    ("AK[Label:13C(6)]GR[Label:13C(6)15N(4)]V", [("AKGRV", [(1, "Label:13C(6)"), (3, "Label:13C(6)15N(4)")])]),
    ("GK[Formula:C2H-3[15N1]O]R", [("GKR", [(1, {"C": 2, "H": -3, "N[15]": 1, "O": 1})])]),
    ("<13C><15N>GAC[Carbamidomethyl]K", [("GACK", [(2, "Carbamidomethyl")])]),
]
LABELS = {"13C": ("C", "C[13]"), "15N": ("N", "N[15]")}


def neutral_losses(path):
    """{(Unimod number, site): [{element: count}, ...]}: Pyteomics leaves the losses out."""
    from lxml import etree
    ns = {"u": "http://www.unimod.org/xmlns/schema/unimod_2"}
    out = {}
    for m in etree.parse(path).iterfind(".//u:mod", ns):
        for s in m.iterfind("u:specificity", ns):
            out[m.get("record_id"), s.get("site")] = [
                {e.get("symbol"): int(e.get("number")) for e in x.iterfind("u:element", ns)} for x in s.iterfind("u:NeutralLoss", ns)]
    return out


def check_table(unimod, lost_at):
    """Every row of the Rust table against Unimod; stops at the first difference."""
    from pyteomics.mass import Composition
    text = (ROOT / "crates/mzlab-core/src/peptide/mods.rs").read_text(encoding="utf-8")
    text = text[text.index("KNOWN: [Known;"):]
    text = text[:text.index("\n];")]
    rows = re.findall(r'row\((\d+), "([^"]+)", "([^"]+)", "([^"]+)"\)(?:, &\[\("(\w+)", "(\w+)"\)\])?', text)
    assert len(rows) == int(re.search(r"Known; (\d+)\]", text).group(1)), "a row of the table was not read"

    def comp(f):
        out = {}
        for iso, el, n in re.findall(r"\[?(\d*)([A-Z][a-z]?)(-?\d*)\]?", f):
            key = f"{el}[{iso}]" if iso else el
            out[key] = out.get(key, 0) + int(n or 1)
        return Composition(out)

    for uid, name, formula, sites, at, lost in rows:
        m = unimod.by_id(int(uid))
        assert m["title"] == name, (uid, name, m["title"])
        assert comp(formula) == m["composition"], (name, formula, m["composition"])
        known = {(s["site"], s["position"]) for s in m["specificity"]}
        for s in sites.split(","):
            end, _, residue = s.partition(":")
            want = residue or end
            assert any(k[0] == want and (not residue or end in k[1]) for k in known), (name, s, known)
        for residue in at:
            assert dict(comp(lost)) in lost_at[uid, residue], (name, residue, lost, lost_at[uid, residue])
    return len(rows)


def ions(residues, mods, labels, unimod):
    """Neutral mass, and every fragment as [series, number, charge, m/z]."""
    from pyteomics.mass import Composition, calculate_mass, std_aa_comp, std_ion_comp

    def comp(m):
        return Composition(m) if isinstance(m, dict) else unimod.by_title(m)["composition"]

    def label(c):
        c = Composition(c)
        for lab in labels:
            el, heavy = LABELS[lab]
            c[heavy] += c.pop(el, 0)
        return c

    def part(a, b):
        c = Composition()
        for i in range(a, b):
            c += std_aa_comp[residues[i]]
        for site, m in mods:
            if a <= {"N": 0, "C": len(residues) - 1}.get(site, site) < b:
                c += comp(m)
        return c + Composition({"H": 2, "O": 1})

    def ends(name, cut):
        """The ion relative to its residues, with the atom at the bond as heavy as the labelled residue it belongs to."""
        c = Composition(std_ion_comp[SERIES[name]])
        el, i, mark, heavy = ("C", cut - 1, "13C", "C[13]") if name in "ax" else ("N", cut, "15N", "N[15]")
        if name not in "by" and any(s == i and str(m).startswith("Label:") and mark in m for s, m in mods):
            c[heavy] += c.pop(el)
        return c

    n, out = len(residues), []
    for cut in range(1, n):
        for name in SERIES:
            if name[0] in "cz" and residues[cut] == "P":
                continue
            first = name in "abc"
            c = label((part(0, cut) if first else part(cut, n)) + ends(name, cut))
            for z in (1, 2):
                out.append([name, cut if first else n - cut, z, round(calculate_mass(composition=c, charge=z), 6)])
    return round(calculate_mass(composition=label(part(0, n))), 6), out


def main():
    import pyteomics.version
    from pyteomics.mass import Unimod
    unimod = Unimod(sys.argv[1])
    print(check_table(unimod, neutral_losses(sys.argv[1])), "modifications agree with Unimod")
    rows = []
    for text, forms in CASES:
        labels = [x for x in LABELS if f"<{x}>" in text]
        done = [ions(residues, mods, labels, unimod) for residues, mods in forms]
        rows.append({"text": text, "forms": [{"mass": m, "ions": i} for m, i in done]})
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "tests/data/peptide/reference.json"
    body = ",\n".join(json.dumps(r, separators=(",", ":")) for r in rows)
    out.write_text(f'{{"made_with":"Pyteomics {pyteomics.version.version}","cases":[\n{body}\n]}}\n', encoding="utf-8")


if __name__ == "__main__":
    main()
