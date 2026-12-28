// Prints the decision JSON that the «Libraries» tab builds for a fixed candidate of a campaign feature (mzlab/web/ident-campagna.js); see tests/test_ident_campagna.py.
import { decisionOf, featureSpectrum } from "../mzlab/web/ident-campagna.js";
const cand = { name: "Fictolol isomer A", formula: "C9H11NO2", lib: "library/banco.json", accession: "BANCO-0001", cos: 0.93, shared: 5, dm: 0.0004, df: "" };
const decision = decisionOf({ pol: "POS", id: 15 }, cand, "2a", false, "rev", "2026-10-17");
const analog = decisionOf({ pol: "POS", id: 15 }, { ...cand, dm: 14.0157, df: "+CH2" }, "", true, "rev", "2026-10-17");
const scope = { supported_resolution: "connectivity", stereochemistry: "unconfirmed", basis: "exact_ms2" };
const keyed = decisionOf({ pol: "POS", id: 15 }, { ...cand, ik: "AAAAAAAAAAAAAA-BBBBBBBBBB-N", scope }, "2a", false, "rev", "2026-10-17");
const rev = { pol: "NEG", id: 7, mz: 200.1, rt: 4.5, proposal: { evidence: { view: { peaks: [{ mz: 100.05, rel: 100 }, { mz: 120.1, rel: 0 }, { mz: 150.2, rel: 40 }] } } } };
console.log(JSON.stringify({ decision, analog, keyed, spectrum: featureSpectrum(rev), none: featureSpectrum({ pol: "POS", id: 1, mz: 100, proposal: { evidence: {} } }), badLevel: decisionOf({ pol: "POS", id: 15 }, cand, "4", false, "rev", "2026-10-17").level }));
