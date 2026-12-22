// @ts-check
// @ts-strict
"use strict";
// Data file «levels/1»: the confidence levels (Schymanski et al. 2014; MSI 2007) and the profiles of thresholds. Pure data (JSON inside the assignment): the module
// livelli.js reads it, tests/test_livelli.py reads it, nothing here is code. A new version of the format is a new file (livelli-2.js), never an edit of the meaning of a key.
// A profile is a set of thresholds plus the gates of the cascade; the gate labels and the sentences are i18n keys (lang/en/).
// Profile "mzlab": the default. Profile "attributio": rules, thresholds and wording of Attributio 1.12.0 (annotate.py), hidden in the interface.
window.LIVELLI_DATI = {
 "format": "levels/1",
 "default": "mzlab",
 "reference": "Schymanski et al., Environ. Sci. Technol. 2014, 48, 2097",
 "scale": "Schymanski scale, label «L» + level (L2a, L3b); the prediction scale of Löffler et al. (ES&T 59:19095, 2025) is another one, label «Prev. N»",
 "levels": ["1", "2a", "2b", "3a", "3b", "4", "5", "0"],
 "profiles": {
  "mzlab": {
   "visible": true,
   "thresholds": {
    "entropy_min": 0.75,
    "peaks_min": 6,
    "peaks_min_few": 3,
    "precursor_ppm_max": 5,
    "scans_min": 1,
    "margin_min": 0.05,
    "entropy_provisional": 0.60,
    "analog_mcos_min": 0.60,
    "few_peaks_max": 6,
    "few_shared_min": 2,
    "few_share_min": 0.5,
    "few_explained_min": 0.6,
    "noisy_entropy_min": 0.75,
    "std_rt_max": 0.1,
    "std_entropy_min": 0.8,
    "std_ppm_max": 5
   },
   "gates": [
    {"id": "prec", "field": "ppm", "op": "<=", "threshold": "precursor_ppm_max", "absolute": true, "unit": "ppm", "role": "source"},
    {"id": "score", "field": "ent", "op": ">=", "threshold": "entropy_min", "role": "source"},
    {"id": "shared", "field": "shared", "op": ">=", "threshold": "peaks_min", "reduced": {"if_field": "nlib", "less_than": 6, "threshold": "peaks_min_few"}, "role": "source"},
    {"id": "scans", "field": "nScans", "op": ">=", "threshold": "scans_min", "role": "confirm"},
    {"id": "distinct", "field": "margin", "op": ">=", "threshold": "margin_min", "role": "confirm"}
   ],
   "standard": [
    {"id": "stdrt", "field": "drt", "op": "<=", "threshold": "std_rt_max", "absolute": true, "unit": "min"},
    {"id": "stdscore", "field": "ent", "op": ">=", "threshold": "std_entropy_min"},
    {"id": "stdppm", "field": "ppm", "op": "<=", "threshold": "std_ppm_max", "absolute": true, "unit": "ppm"}
   ],
   "provisional": {"field": "ent", "threshold": "entropy_provisional"},
   "noise_peak_max": 0.1,
   "without_proofs": "5",
   "points": {
    "version": 1,
    "reference": "stepped points per proof after Alygizakis et al., TrAC 2023, as an explanation and never as a learned model: the total orders the candidates, the level stays the cascade above (2b and 1 only by the chemist). A proof 'against' earns no points and is never offset. Steps are listed best first; a string is the key of a threshold of 'soglie'.",
    "tolerances": {"mass_ppm": "precursor_ppm_max", "ms2_margin": "margin_min"},
    "proofs": {
     "mass": {"op": "<=", "absolute": true, "unit": "ppm", "steps": [{"threshold": 2, "points": 2}, {"threshold": 5, "points": 1}]},
     "isotopes": {"op": ">=", "provisional": true, "steps": [{"threshold": 0.9, "points": 2}, {"threshold": 0.7, "points": 1}]},
     "MS2": {"op": ">=", "requires": {"op": ">=", "threshold": "peaks_min"}, "steps": [{"threshold": "entropy_min", "points": 3}, {"threshold": "entropy_provisional", "points": 1}]},
     "fragments": {"op": ">=", "provisional": true, "steps": [{"threshold": 0.8, "points": 2}, {"threshold": 0.5, "points": 1}]},
     "network": {"op": ">=", "provisional": true, "steps": [{"threshold": 0.5, "points": 1}]},
     "kinetics": {"op": "<=", "maximum": 0, "maximum_if_weighted": 1, "steps": [{"threshold": 0.693, "points": 1}]},
     "controls": {"op": ">=", "steps": [{"threshold": 3, "points": 2}, {"threshold": 1, "points": 1}]},
     "RT": {"op": ">=", "steps": []},
     "frequency": {"op": ">=", "provisional": true, "steps": [{"threshold": 0.75, "points": 1}]},
     "external": {"op": ">=", "steps": [{"threshold": 0.64, "points": 2}]}
    }
   }
  },
  "attributio": {
   "visible": false,
   "source": "attributio 1.12.0 (commit 2bde634), annotate.py: AnnotationSettings, LEVEL_BASIS_LABEL, level_reasons; only thresholds, rules and wording",
   "thresholds": {
    "cosine_min": 0.70,
    "shared_ions_min": 4,
    "precursor_ppm_max": 15.0,
    "cosine_conflict_margin": 0.05,
    "cosmic_min": 0.64,
    "library_structure_ppm_max": 20.0,
    "rt_group_tol_min": 0.20
   },
   "gates": [
    {"id": "score", "field": "cos", "op": ">=", "threshold": "cosine_min", "role": "source"},
    {"id": "shared", "field": "shared", "op": ">=", "threshold": "shared_ions_min", "role": "source"},
    {"id": "prec", "field": "ppm", "op": "<=", "threshold": "precursor_ppm_max", "absolute": true, "unit": "ppm", "role": "source"},
    {"id": "distinct", "field": "marginCos", "op": ">=", "threshold": "cosine_conflict_margin", "role": "confirm"}
   ],
   "standard": [],
   "provisional": null,
   "without_proofs": "0",
   "cascade": [
    {"level": "1", "basis": "reference standard", "rule": "user standard: mass + RT + MS/MS (cosine with the spectrum of the standard of the SAME ion)"},
    {"level": "2a", "basis": "spectral library", "rule": "at least one valid EXPERIMENTAL library source (mzCloud, MassBank, MoNA): cosine >= cosine_min AND shared ions >= shared_ions_min AND precursor within precursor_ppm_max (beyond = analogue, never 2a)"},
    {"level": "2b", "basis": "diagnostic evidence", "rule": "ONLY by decision of the chemist, never automatic (the programme may propose, not assign): probable structure from diagnostic fragments and in-silico spectra (MetFrag, CFM-ID, SIRIUS/CSI:FingerID) or an unambiguous chemical context without a standard in the library; from 2a, 3a, 3b or 4, refused on 5 and 0 with a warning; the RT rule wins over 2b"},
    {"level": "3a", "basis": "name conflict", "rule": "valid sources that name different structures (first InChIKey block) and the best ahead by less than cosine_conflict_margin"},
    {"level": "3a", "basis": "isomers not discriminated", "rule": "the same library compound at two or more RT (beyond rt_group_tol_min)"},
    {"level": "3a", "basis": "RT isomer", "rule": "the user standard elutes at another RT: another isomer"},
    {"level": "3a", "basis": "expert review", "rule": "the chemist judges a 2a match insufficient"},
    {"level": "3a", "basis": "putative library", "rule": "OFF by default (putative_library_level3): a library entry named 'Spectral Match to ...' or propagated, that passes the gates of a source"},
    {"level": "3a", "basis": "CSI:FingerID", "rule": "CSI:FingerID structure with COSMIC (ConfidenceScoreApproximate) >= cosmic_min (0.64 is roughly 10% FDR for the paper's confidence score, a guide with no guarantee; applied here to the Approximate score, Hoffmann et al. 2022); never downgrades a library match"},
    {"level": "0", "basis": "suspect-RT", "rule": "standard found by mass + RT but MS/MS not confirmed: outside the counts"},
    {"level": "0", "basis": "none", "rule": "detected, no annotation"}
   ],
   "excluded_sources": [
    "propagated GNPS2 annotations (name starting with 'Candidate', or containing '(known structural isomers' or '(delta mass:'): never a source",
    "mzMine lipids with method = 'matchedlipid': not spectral matches",
    "structure (SMILES/InChI/InChIKey/formula) of the mzMine library: used only if the formula explains the precursor of the entry within library_structure_ppm_max with the declared adduct or a common one (known bug of mzMine exports: reused keys)"
   ],
   "name_cleaning": {
    "prefixes": ["Massbank:", "MassbankEU:", "MoNA:", "ReSpect:", "Spectral Match to "],
    "cut": "only the part before '|'",
    "suffixes": [" from NIST14", " - 30.0 eV", " - 40.0 eV", " - 20.0 eV"],
    "leading_accession_regex": "^(?:[A-Z]{2,3}\\d{5,}|\\d{5,})\\s+",
    "trailing_energy_regex": "_CE\\d+(?:\\.\\d+)?$"
   },
   "basis_texts_en": {
    "reference standard": "Confirmed by reference standard: mass + RT + MS/MS (L1)",
    "spectral library": "Spectral library match (L2a)",
    "diagnostic evidence": "Structure supported by diagnostic fragments, in-silico spectra or an unambiguous chemical context, judged by the chemist (L2b)",
    "name conflict": "Spectral library matches of different structures that the spectrum does not tell apart (best match ahead by less than the margin): named by the best match (L3a)",
    "isomers not discriminated": "Spectral library match of the same compound at two or more retention times: the spectrum does not tell the isomers apart (L3a)",
    "RT isomer": "Spectral library match at a retention time other than the reference standard's: another isomer (L3a)",
    "expert review": "Spectral library match judged insufficient by the chemist (L3a)",
    "putative library": "Putative library match (analog/in-silico, L3a)",
    "CSI:FingerID": "CSI:FingerID structure (COSMIC conf >= {cosmic}, ~10% FDR, L3a)",
    "suspect-RT": "Reference standard, mass + RT only, MS/MS not confirmed (suspect-RT, L0)",
    "none": "Unannotated (DETECTED)"
   }
  },
  "lr": {
   "visible": false,
   "source": "unit resolution (triple quadrupole, nominal masses): never above 4 (an MS2 does not raise a level, decision D6 of Tabui), a nominal mass is a candidate and not an identification; 4 when the nominal formula alone explains the ion; 5 otherwise",
   "cap": "4",
   "thresholds": {
    "entropy_min": 0.75,
    "peaks_min": 6,
    "peaks_min_few": 3,
    "precursor_ppm_max": 350,
    "scans_min": 1,
    "margin_min": 0.05,
    "entropy_provisional": 0.60,
    "analog_mcos_min": 0.60
   },
   "gates": [
    {"id": "prec", "field": "ppm", "op": "<=", "threshold": "precursor_ppm_max", "absolute": true, "unit": "mDa", "role": "source"},
    {"id": "score", "field": "ent", "op": ">=", "threshold": "entropy_min", "role": "source"},
    {"id": "shared", "field": "shared", "op": ">=", "threshold": "peaks_min", "reduced": {"if_field": "nlib", "less_than": 6, "threshold": "peaks_min_few"}, "role": "source"},
    {"id": "scans", "field": "nScans", "op": ">=", "threshold": "scans_min", "role": "confirm"},
    {"id": "distinct", "field": "margin", "op": ">=", "threshold": "margin_min", "role": "confirm"}
   ],
   "standard": [],
   "provisional": {"field": "ent", "threshold": "entropy_provisional"},
   "without_proofs": "5"
  }
 }
};
