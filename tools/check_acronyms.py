"""Count the open papers behind each short name of mzlab/chem/acronyms.csv and write the counts in its `papers` column.

Run by hand, with network:  python3 tools/check_acronyms.py [--all]
A pair is kept when papers write the compound and then its short name, «carbamazepine (CBZ)»: Europe PMC (EMBL-EBI) is asked for that phrase, for the
name of the catalogue and for its other spellings in USUAL. The rows without a count are asked; `--all` asks for every row again.
A pair in fewer than MIN_PAPERS papers is listed on stderr (exit 1): remove the row. A short name that several compounds share has one row for each; there a
compound also needs MIN_SHARED papers or 2 % of the papers of the first one, so that a rare use does not turn a clear short name into a question.
The table holds facts (a short name, a compound, a count); no text of a paper is copied.
"""
import collections
import csv
import json
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

CSV = Path(__file__).resolve().parents[1] / "mzlab" / "chem" / "acronyms.csv"
URL = "https://www.ebi.ac.uk/europepmc/webservices/rest/search?"
MIN_PAPERS, MIN_SHARED, SHARE = 5, 20, 0.02
# the spelling papers use, where the name of the catalogue is another one
USUAL = {
    "1-naphthaleneacetic acid": ["naphthaleneacetic acid", "α-naphthaleneacetic acid"],
    "17alpha-ethinylestradiol": ["17α-ethinylestradiol", "ethinylestradiol", "ethinyl estradiol"],
    "17beta-estradiol": ["17β-estradiol", "estradiol"],
    "2-acrylamido-2-methylpropanesulfonic acid": ["2-acrylamido-2-methyl-1-propanesulfonic acid", "2-acrylamido-2-methylpropane sulfonic acid"],
    "2-hydroxyatrazine": ["hydroxyatrazine"],
    "2-propanol": ["isopropanol", "isopropyl alcohol"],
    "4-dodecylbenzenesulfonic acid": ["linear alkylbenzene sulfonate", "linear alkylbenzene sulfonates"],
    "HFPO-DA (GenX)": ["hexafluoropropylene oxide dimer acid"],
    "N-vinylcaprolactam": ["N-vinyl caprolactam"],
    "N-vinylpyrrolidone": ["N-vinyl pyrrolidone", "vinylpyrrolidone"],
    "TBEP": ["tris(2-butoxyethyl) phosphate"],
    "TCPP": ["tris(1-chloro-2-propyl) phosphate"],
    "TDCPP": ["tris(1,3-dichloro-2-propyl) phosphate"],
    "TPHP": ["triphenyl phosphate"],
    "TnBP": ["tributyl phosphate"],
    "acesulfame": ["acesulfame potassium", "acesulfame K"],
    "acetaminophen": ["paracetamol"],
    "acetylsalicylic acid": ["aspirin"],
    "avobenzone": ["butyl methoxydibenzoylmethane"],
    "benzophenone-3": ["oxybenzone"],
    "bis(2-ethylhexyl) adipate": ["dioctyl adipate", "di(2-ethylhexyl) adipate"],
    "bis(2-ethylhexyl) phthalate": ["di(2-ethylhexyl) phthalate", "dioctyl phthalate"],
    "bis(2-ethylhexyl) terephthalate": ["dioctyl terephthalate", "di(2-ethylhexyl) terephthalate"],
    "bisphenol A bis(diphenyl phosphate)": ["bisphenol A bis(diphenylphosphate)"],
    "bisphenol A glycidyl methacrylate": ["bisphenol A-glycidyl methacrylate", "bisphenol A diglycidyl methacrylate", "bisphenol-A glycidyl methacrylate"],
    "cefalexin": ["cephalexin"],
    "chlormequat": ["chlormequat chloride", "chlorocholine chloride"],
    "delta9-tetrahydrocannabinol": ["tetrahydrocannabinol"],
    "desethylatrazine": ["deethylatrazine"],
    "desethylterbuthylazine": ["deethylterbuthylazine"],
    "desisopropylatrazine": ["deisopropylatrazine"],
    "desvenlafaxine": ["O-desmethylvenlafaxine"],
    "di-n-octyl phthalate": ["dioctyl phthalate"],
    "diatrizoic acid": ["diatrizoate"],
    "diisononyl cyclohexane-1,2-dicarboxylate": ["1,2-cyclohexane dicarboxylic acid diisononyl ester"],
    "diphenyl(2,4,6-trimethylbenzoyl)phosphine oxide": ["diphenyl (2,4,6-trimethylbenzoyl) phosphine oxide", "2,4,6-trimethylbenzoyl-diphenylphosphine oxide"],
    "ensulizole": ["phenylbenzimidazole sulfonic acid"],
    "epsilon-caprolactam": ["caprolactam"],
    "mesalazine": ["5-aminosalicylic acid"],
    "octinoxate": ["ethylhexyl methoxycinnamate", "octyl methoxycinnamate"],
    "orthophenylphenol": ["o-phenylphenol", "ortho-phenylphenol", "2-phenylphenol"],
    "parathion-methyl": ["methyl parathion"],
    "phenylbis(2,4,6-trimethylbenzoyl)phosphine oxide": ["phenylbis(2,4,6-trimethylbenzoyl) phosphine oxide", "bisacylphosphine oxide"],
    "rifampicin": ["rifampin"],
    "sulfamethazine": ["sulfadimidine"],
    "trimethylolpropane triacrylate": ["trimethylol propane triacrylate"],
    "tris(2-ethylhexyl) trimellitate": ["trioctyl trimellitate"],
    "valproic acid": ["valproate"],
}


def papers(row):
    best = 0
    for name in [row["compound"]] + USUAL.get(row["compound"], []):
        q = urllib.parse.urlencode({"query": f'"{name} {row["acronym"]}"', "format": "json", "pageSize": 1, "synonym": "false"})
        for attempt in range(5):
            try:
                with urllib.request.urlopen(URL + q, timeout=30) as r:
                    best = max(best, json.load(r)["hitCount"])
                break
            except OSError:
                time.sleep(1 + attempt)
        else:
            sys.exit(f"Europe PMC did not answer for {row['acronym']}")
    return best


def weak(rows):
    """The rows whose count is too low to keep."""
    top = collections.defaultdict(int)
    for r in rows:
        top[r["acronym"].lower()] = max(top[r["acronym"].lower()], int(r["papers"]))
    def least(r):
        first = top[r["acronym"].lower()]
        return MIN_PAPERS if int(r["papers"]) == first else max(MIN_PAPERS, min(MIN_SHARED, SHARE * first))
    return [r for r in rows if int(r["papers"]) < least(r)]


if __name__ == "__main__":
    rows = list(csv.DictReader(CSV.open(encoding="utf-8", newline=""), delimiter=";"))
    ask = [r for r in rows if "--all" in sys.argv[1:] or not r["papers"]]
    with ThreadPoolExecutor(6) as pool:
        for r, n in zip(ask, pool.map(papers, ask)):
            r["papers"] = str(n)
    with CSV.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, ["acronym", "compound", "papers"], delimiter=";", lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    low = weak(rows)
    for r in low:
        print(f"{r['acronym']}: only {r['papers']} papers for {r['compound']}", file=sys.stderr)
    sys.exit(1 if low else 0)
