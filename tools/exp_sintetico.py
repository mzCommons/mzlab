"""Synthetic Waters MassLynx methods (`.EXP`, plain text) for the tests; invented numbers and names, no laboratory data.
Only the lines the reader uses, in the layout of the format (docs/agenti/method-waters.md).
  python3 tools/exp_sintetico.py OUT_DIR   writes mrm.EXP, sir.EXP, scan.EXP, product.EXP, cut.EXP, other.EXP"""
import sys
from pathlib import Path


def general(functions: int, minutes: float) -> list[str]:
    return ["GENERAL INFORMATION", "ExperimentName,Untitled", "VersionNumber,1", f"ExperimentDuration,{minutes:g}", "ReferenceSetMass,500",
            f"NumberOfFunctions,{functions}", "FunctionTypes,Invented", ""]


def function(n: int, kind: str, polarity: str = "Positive", mz=(50, 600), **more) -> list[str]:
    head = [f"FUNCTION {n}", "", f"FunctionType,{kind}", "FunctionDataFormat,Centroid", f"FunctionPolarity,{polarity}", f"FunctionStartMass,{mz[0]:g}",
            f"FunctionEndMass,{mz[1]:g}", "FunctionStartTime(min),0", "FunctionEndTime(min),10", "FunctionScanTime(sec),0.5", "FunctionOnOffState,1"]
    return head + [f"{k},{v}" for k, v in more.items()]


def channels(rows, sir: bool = False) -> list[str]:
    """`rows`: (Q1, Q3, dwell in s, collision energy, name); a SIR channel has neither Q3 nor energy."""
    out = [f"NoOfChannels,{len(rows)}"]
    for i, (q1, q3, dwell, ce, name) in enumerate(rows, 1):
        out += [f"Mass(amu)_{i},{q1:.4f}"] + ([] if sir else [f"Mass2(amu)_{i},{q3:.4f}"])
        out += [f" AutoDwell_{i},0", f"Dwell(s)_{i},{dwell:.4f}", f"ConeVoltage(V)_{i},30.0000"]
        out += ([] if sir else [f"CollisionEnergy(V)_{i},{ce:.4f}"]) + [f"CompoundName_{i},{name}", f"CompoundFormula_{i},"]
    return out


def text(lines: list[str]) -> bytes:
    return ("\r\n".join(lines) + "\r\n").encode("cp1252")


def methods() -> dict[str, bytes]:
    a = [(301.2, 111.1, 0.025, 18, "Alfa, first"), (301.2, 93.4, 0.025, 27, "Alfa, first")]
    b = [(255.3, 137.6, 0.1, 22, "Béta")]
    mrm = general(2, 12) + function(1, "MRM", UseTunePageCE=0) + channels(a) + [""] + function(2, "MRM", "Negative", UseTunePageCE=0) + channels(b)
    return {
        "mrm.EXP": text(mrm),
        "sir.EXP": text(general(1, 8) + function(1, "SIR") + channels([(222.2, None, 0.05, None, "Gamma"), (333.3, None, 0.05, None, "Delta")], sir=True)),
        "scan.EXP": text(general(1, 60) + function(1, "MS1 Scan", mz=(80, 720), UseTunePageCE=1, CollisionEnergy=6)),
        "product.EXP": text(general(1, 60) + function(1, "Daughter Scan", mz=(60, 410), SetMass=402.5, CollisionEnergy=24, UseTunePageCE=0, UseCERamp=0)),
        "cut.EXP": text(mrm[: mrm.index("FUNCTION 2")]),
        "other.EXP": text(["Symbol table", "Mass,1"]),
    }


def write(folder) -> Path:
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in methods().items():
        (folder / name).write_bytes(data)
    return folder


if __name__ == "__main__":
    write(sys.argv[1])
