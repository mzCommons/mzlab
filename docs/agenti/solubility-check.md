# Impossible logS estimate (`solubility-check.js`)

`logS` is the one estimate the engine does not compute: it comes from OpenChemLib (`MoleculeProperties.logS`, log10 mol/L of the neutral graph), in the Drawing panel and in the candidate card of the library window. Its increment system has no term for a few rings and then adds large positive contributions: every nitrogen of a 1,2,5-thiadiazole adds +2.9, so timolol gets +1.53, that is 34 mol/L.

`mzlab/web/solubility-check.js` exports `logSImpossible(logS, logP)`, used by both surfaces so one structure gets one answer:

- above `WATER_LOG_S` (1.74, the 55 mol/L of pure water) nothing is soluble;
- above `0.5 - logP + SLACK` (`SLACK` 1.5) the value sits too far over the ceiling of the general solubility equation (Jain and Yalkowsky 2001, `logS = 0.5 - 0.01 (mp - 25) - logP`, written for a compound melting at 25 °C or below, the most soluble case).

With no `logP` only the water bound applies. A missing estimate is not impossible: the caller already writes a dash for it.

Where the answer is true the page writes `–` in place of the number, with `common.logs.impossible` as tooltip: `disegno-proprieta.js` (side panel), `draw.js` (properties table, `muted` cell), `libreria-revisione.js` (candidate card, flag `logSImpossible` from `libreria-struttura.js`). The estimate itself stays in the object, so the parity test of the card keeps comparing the same numbers.

Measured with the vendor bundle (9.25.1): hidden for timolol and bare 1,2,5-thiadiazole; kept for caffeine, ethanol, glucose, benzene and propranolol. Test: `tests/test_solubility_check.py` (bounds and real structures, Node).
