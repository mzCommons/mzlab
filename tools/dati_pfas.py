"""A synthetic negative-mode Orbitrap-like file set of PFAS-like ions (all numbers invented): seven perfluoroalkyl carboxylic acids that differ by CF2, two unrelated ions
and the MS2 scans of two of the acids. tests_e2e/e2e_kmd.py and tools/manual_shots_hr.py use it, so the test and the documentation pictures show the same data."""
import numpy as np
import dati_sintetici as ds
from pathlib import Path

NAMES = ["HR_t0", "HR_t30"]
PF = 321.4567
PFCA = [212.97918, 262.97599, 312.97279, 362.96959, 412.96640, 462.96320, 512.96001]       # [M-H]- of the C4..C10 perfluoroalkyl carboxylic acids
RT = [3.1, 4.6, 5.9, 7.0, 8.0, 8.9, 9.7]
FE, EL = 18.99840316273, 0.00054857990946
CFN = lambda n: n * 12 + (2 * n + 1) * FE + EL                                              # CnF(2n+1)- (anion)
# MS2 that the file contains: precursor -> [(fragment m/z, relative intensity)]; PFOA has the ladder and the loss of CO2, the C6 acid only the ladder start, the third ion is unrelated
MS2 = {PFCA[4]: [(CFN(1), .3), (CFN(2), .4), (CFN(3), 1.), (CFN(4), .5), (PFCA[4] - 43.98983, .8)], PFCA[2]: [(CFN(1), .5), (CFN(2), 1.)], 301.1234: [(101.0233, 1.), (155.5, .4), (210.7, .3)]}
def pfas_dda(path, rng, ions, ms2):
    """Orbitrap-like negative file (all numbers invented): Full Scans with the ions (m/z, RT, sigma, amplitude) and an MS2 of each ion of `ms2` while it is intense."""
    pre, specs, rts, tic, idx = "controllerType=0 controllerNumber=1 scan=", [], [], [], 0
    def spec(rt, level, mz, it, scan_extra, prec=""):
        o = np.argsort(mz); mz = np.array(mz)[o]; it = np.array(it)[o]; b = int(np.argmax(it))
        return (f'<spectrum index="{idx}" id="{pre}{idx + 1}" defaultArrayLength="{len(mz)}">' + ds._cvp("MS:1000579" if level == 1 else "MS:1000580", "scan") + ds._cvp("MS:1000511", "ms level", level)
                + ds._cvp("MS:1000129", "negative scan") + ds._cvp("MS:1000127", "centroid spectrum") + ds._cvp("MS:1000504", "base peak m/z", f"{mz[b]:.6f}", ds._U_MZ)
                + ds._cvp("MS:1000505", "base peak intensity", f"{it[b]:.6g}") + ds._cvp("MS:1000285", "total ion current", f"{float(it.sum()):.6g}")
                + f'<scanList count="1">{ds._cvp("MS:1000795", "no combination")}<scan>' + ds._cvp("MS:1000016", "scan start time", f"{rt:.6f}", ' unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"')
                + scan_extra + '</scan></scanList>' + prec + '<binaryDataArrayList count="2">' + ds._arr("MS:1000514", "m/z array", mz) + ds._arr("MS:1000515", "intensity array", it) + "</binaryDataArrayList></spectrum>")
    for rt in np.arange(0.5, 12.0, 0.04):
        mz = list(rng.uniform(100, 900, 100)); it = list(rng.lognormal(np.log(3e3), 0.5, 100)); vals = {}
        for m, c, sg, a in ions:
            v = a * float(ds._g(rt, c, sg)) * rng.normal(1, 0.02)
            if v >= 1e3: mz.append(m * (1 + rng.normal(0, 0.8e-6))); it.append(v); vals[m] = v
        sc = ds._cvp("MS:1000800", "mass resolving power", 60000) + ds._cvp("MS:1000512", "filter string", "FTMS - p ESI Full ms [100.0000-900.0000]")
        specs.append(spec(rt, 1, mz, it, sc)); rts.append(rt); tic.append(float(np.sum(it))); ref = idx; idx += 1
        for m, fr in ms2.items():
            if vals.get(m, 0) < 1.5e5: continue
            fm = [f * (1 + rng.normal(0, 0.8e-6)) for f, _ in fr] + list(rng.uniform(60, m, 6)); fi = [r * vals[m] * .2 for _, r in fr] + list(rng.lognormal(np.log(1.5e3), .4, 6))
            sc2 = ds._cvp("MS:1000800", "mass resolving power", 15000) + ds._cvp("MS:1000512", "filter string", f"FTMS - p ESI d Full ms2 {m:.4f}@hcd30.00 [50.0000-{m + 10:.4f}]")
            prec = (f'<precursorList count="1"><precursor spectrumRef="{pre}{ref + 1}"><isolationWindow>' + ds._cvp("MS:1000827", "isolation window target m/z", f"{m:.6f}", ds._U_MZ)
                    + ds._cvp("MS:1000828", "isolation window lower offset", .75, ds._U_MZ) + ds._cvp("MS:1000829", "isolation window upper offset", .75, ds._U_MZ) + "</isolationWindow>"
                    + '<selectedIonList count="1"><selectedIon>' + ds._cvp("MS:1000744", "selected ion m/z", f"{m:.6f}", ds._U_MZ) + ds._cvp("MS:1000041", "charge state", -1) + "</selectedIon></selectedIonList><activation>"
                    + ds._cvp("MS:1000422", "beam-type collision-induced dissociation") + ds._cvp("MS:1000045", "collision energy", 30.0, ' unitCvRef="UO" unitAccession="UO:0000266" unitName="electronvolt"') + "</activation></precursor></precursorList>")
            specs.append(spec(rt + .004, 2, fm, fi, sc2, prec)); idx += 1
    chroms = [ds._chrom(0, "TIC", np.array(rts), np.array(tic))]
    Path(path).write_text(ds._hr_head("exploris", False, Path(path).stem) + f'<spectrumList count="{len(specs)}">' + "".join(specs) + "</spectrumList>"
                          + f'<chromatogramList count="{len(chroms)}">' + "".join(chroms) + "</chromatogramList></run></mzML>", encoding="utf-8")
SER = [(mz, rt, 0.06, 4e5) for mz, rt in zip(PFCA, RT)] + [(301.1234, 6.0, .06, 4e5), (455.3141, 2.0, .06, 4e5)]
rows = [(i + 1, mz, rt) for i, (mz, rt) in enumerate(zip(PFCA, RT))] + [(20, 301.1234, 6.0), (21, 455.3141, 2.0)]
CSV = "row ID,row m/z,row retention time," + ",".join(n + " Peak area" for n in NAMES) + "\n" + "\n".join(f"{i},{mz},{rt},1000,2000" for i, mz, rt in rows)


def write_set(out: Path) -> None:
    """The two files of NAMES in the folder `out` (the same ions, another seed each)."""
    out.mkdir(parents=True, exist_ok=True)
    for i, n in enumerate(NAMES):
        pfas_dda(out / (n + ".mzML"), np.random.default_rng(10 + i), SER, MS2)

