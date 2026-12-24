"""The page hides an OpenChemLib logS estimate that no compound can reach (mzlab/web/solubility-check.js)."""
import json
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def run(code: str):
    js = f'import {{ logSImpossible, WATER_LOG_S }} from "{(WEB / "solubility-check.js").as_posix()}";\n{code}'
    out = subprocess.run(["node", "--input-type=module", "-e", js], capture_output=True, text=True, encoding="utf-8", check=True)
    return json.loads(out.stdout)


def test_bounds_of_the_rule():
    got = run("""
      console.log(JSON.stringify({
        water: WATER_LOG_S,
        above_water: logSImpossible(2.0, -5),
        at_ceiling: logSImpossible(0.5 - 1 + 1.5, 1),
        over_ceiling: logSImpossible(0.5 - 1 + 1.6, 1),
        no_logp: logSImpossible(1.0, null),
        no_logp_above_water: logSImpossible(1.8, null),
        missing: logSImpossible(null, 1),
        ordinary: logSImpossible(-3.2, 2.4)
      }));""")
    assert got["water"] == 1.74
    assert got["above_water"] and got["over_ceiling"] and got["no_logp_above_water"]
    assert not got["at_ceiling"] and not got["no_logp"] and not got["missing"] and not got["ordinary"]


def test_real_structures():
    """Timolol: every nitrogen of its thiadiazole adds +2.9, so the estimate reaches 34 mol/L."""
    got = run(f"""
      const O = (await import("{(WEB / "vendor" / "openchemlib.js").as_posix()}")).default;
      const of = s => {{ const p = new O.MoleculeProperties(O.Molecule.fromSmiles(s)); return logSImpossible(p.logS, p.logP); }};
      console.log(JSON.stringify({{
        timolol: of("CC(C)(C)NCC(O)COc1nsnc1N1CCOCC1"),
        caffeine: of("Cn1cnc2c1c(=O)n(C)c(=O)n2C"),
        ethanol: of("CCO"),
        glucose: of("OCC1OC(O)C(O)C(O)C1O"),
        benzene: of("c1ccccc1")
      }}));""")
    assert got["timolol"]
    assert not any(got[name] for name in ("caffeine", "ethanol", "glucose", "benzene"))
