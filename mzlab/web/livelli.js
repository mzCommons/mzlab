// @ts-strict
"use strict";
// The confidence levels of the identifications (Schymanski et al. 2014; MSI 2007): ONE module used by «Cos'è?», «Identifica tutte le MS2» and mzFinder (same words, same colours).
// The rules and the thresholds are in the data file livelli-1.js (format «levels/1»); here only the cascade that reads them. Always «candidate, level N, evidence», never «it is X».
// Every result has two distinct fields: `proposed` (what the programme computes) and `decided` (empty until the chemist decides; 2b can only be written there).
// The user's thresholds are in localStorage `qqq.lib.thresholds` and in the workflow file. Pure functions: no DOM, so that node can test them (tests/test_livelli.py).
// a standard hit with only a cosine is read on the same threshold and its gate names the score
const stdGate = (g, std) => (g.id === "stdscore" && std.ent == null ? { ...g, id: "stdscore_cos" } : g);
// 3a from the listed fragments of a suspect of screen.suspects found in the MS2: never in a capped profile (unit resolution); null when the evidence is short
const suspectFragments = (sp, P, TT) => (sp && !P.cap && sp.matched > 0 && sp.matched >= (TT.sospetto_frammenti_min ?? 2) ? sp : null);
// 3a for a library entry with few peaks (a short entry cannot meet the entropy and peak-count gates): precursor in tolerance, enough of its peaks found and enough of the query's intensity explained; never 2a
const fewPeaks = (b, T) => T.few_peaks_max != null && b.nlib != null && b.explained != null && b.nlib <= T.few_peaks_max && b.shared >= T.few_shared_min && b.shared / b.nlib >= T.few_share_min && b.explained >= T.few_explained_min && Math.abs(b.dprec) <= T.precursor_ppm_max;
// 3a for a match under weak noise: the entropy is the only source gate that fails, and it passes without the weak unmatched peaks of the query (entDn, given by the engine); never 2a
const noisyMatch = (b, bad, T) => T.noisy_entropy_min != null && b.entDn != null && bad.every(g => g.id === "score") && b.entDn >= T.noisy_entropy_min;
// Non-lipid hits: same first InChIKey block, or same name without appended adduct («… [M+H]+»), case and punctuation; «unknown» only by key (Rust: flow_level::same)
const nameKey = (c, raw = false) => { const w = String(c.name || "").trim().split(/\s+/); if (w.length > 1 && /^(\[\d*[Mm][+\-\]].*|\d*M([+-]|([+-]\d*(FA|H[Aa]c|Ac|ACN|MeOH|DMSO|TFA|((Na|Cl|Br|Li|Si|Ca|Mg|Fe|Zn|Cs|Ag|[CHNOSPFIK])\d*)+))+\]?\d*[+*-]*))$/.test(w[w.length - 1])) w.pop(); if (raw) return w.join(" "); const n = w.join("").toLowerCase().replace(/[^\p{Alphabetic}\p{N}]+/gu, ""); return /^(unknown.*|na|null)?$/.test(n) ? "" : n; };
// Flow identity only. Shorthand punctuation carries structural resolution (Rust: flow_level/identity.rs).
function confidenceLipid(c) {
  if (!String(c.name || "").includes(":")) return "";
  const m = /^(FA|CAR|CE|NAE|LPC|LPE|LPA|LPG|LPI|LPS|MG|PC|PE|PA|PG|PI|PS|DG|BMP|TG|LCL|CL|SPB|CER|CERP|HEXCER|HEX2CER|HEX3CER|SHEXCER|SM)(?= |\()(.+)$/.exec(nameKey(c, true).toUpperCase());
  if (!m) return "";
  let tail = m[2].replace(/ /g, "");
  if (tail.startsWith("(") && tail.endsWith(")")) tail = tail.slice(1, -1);
  if (!/^(?:O-|P-|[DTM])?\d+:\d/.test(tail)) return "";
  return m[1] + " " + (tail.includes("/") ? tail : tail.split("_").sort().join("_"));
}
const sameConfidenceHit = (a, b) => {
  const left = confidenceLipid(a), right = confidenceLipid(b);
  if (left || right) return left === right && String(a.ik || "").toUpperCase() === String(b.ik || "").toUpperCase();
  const x = String(a.ik || "").slice(0, 14).toUpperCase(); if (x && x === String(b.ik || "").slice(0, 14).toUpperCase()) return true; const n = nameKey(a); return !!n && n === nameKey(b); };
// L2a proposes a structure: the best compound (any of its spectra) states one as a key, a SMILES or a lipid shorthand name (#10608).
const statesStructure = (best, list) => !!confidenceLipid(best) || list.some(c => (c.ik || c.smiles || c.stated) && (c === best || sameConfidenceHit(best, c)));
const LIVELLI = (() => {
  const D = (typeof window !== "undefined" ? window : globalThis).LIVELLI_DATI;
  const KEY = NOMI.KEY("lib.thresholds"), ORDER = D.levels;
  const t = (k, p) => (typeof I18N !== "undefined" ? I18N.t(k, p) : k);
  // lsObj lives in i18n.js (not loaded under node)
  const read = () => { if (typeof lsObj === "function") return lsObj(KEY); try { const o = JSON.parse(localStorage.getItem(KEY) || "{}"); return o && typeof o === "object" ? o : {}; } catch (e) { return {}; } };
  const write = o => { try { localStorage.setItem(KEY, JSON.stringify(o)); } catch (e) { /* not available */ } };

  // ------------------------------------------------------------ profiles and thresholds
  const names = (all = false) => Object.keys(D.profiles).filter(n => all || D.profiles[n].visible);
  function profileName(st = read()) { return D.profiles[st.profile] ? st.profile : D.default; }
  function profile(name) { return D.profiles[name || profileName()]; }
  function thresholds(name, st = read()) {            // data file < the user's values of this profile
    const n = name || profileName(st), base = { ...D.profiles[n].thresholds }, mine = (st[n] && typeof st[n] === "object") ? st[n] : {};
    for (const [k, v] of Object.entries(mine)) if (k in base && typeof v === "number" && v >= 0) base[k] = v;
    return base;
  }
  function setThreshold(key, v, name) {
    const st = read(), n = name || profileName(st); if (!(key in D.profiles[n].thresholds) || !(v >= 0)) return false;
    st[n] = { ...(st[n] || {}), [key]: v }; write(st); return true;
  }
  function reset() { write({}); }
  // what the workflow file keeps
  const exportState = () => ({ format: D.format, profile: profileName(), thresholds: thresholds() });
  // accepts the workflow-file format only
  function importState(o) {
    if (!o || typeof o !== "object") return;
    if (o.format === D.format && o.thresholds) { const n = D.profiles[o.profile] ? o.profile : D.default; write({ profile: n, [n]: o.thresholds }); }
  }

  // ------------------------------------------------------------ the gates
  const num = (v, d) => (v == null || !isFinite(v) ? "–" : (typeof I18N !== "undefined" ? I18N.fix(v, d) : Number(v).toFixed(d)));
  const dec = g => (g.id === "score" || g.id === "distinct" || (g.id === "stdscore" || g.id === "stdscore_cos") ? 2 : g.unit === "ppm" || g.unit === "min" ? 1 : 0);
  function evalGate(g, vals, T) {
    let thr = T[g.threshold]; const r = g.reduced;
    if (r && vals[r.if_field] != null && vals[r.if_field] < r.less_than) thr = T[r.threshold];
    let v = vals[g.field]; const known = v != null && !Number.isNaN(v);
    if (known && g.absolute) v = Math.abs(v);
    const ok = known && (g.op === "<=" ? v <= thr : v >= thr), dm = dec(g), inf = v === Infinity;
    const label = t(`lv.gate.${g.id === "score" ? g.field : g.id}`), unit = g.unit ? " " + g.unit : "";
    const txt = `${label} ${inf ? "∞" : num(v, dm)} vs ${num(thr, dm)}${unit} ${ok ? "✓" : "✗"}`;
    return { id: g.id, role: g.role || "", value: known ? v : null, thr, op: g.op, unit: g.unit || "", ok, txt };
  }
  // first InChIKey block (or the name)
  const ikKey = c => { const k = String(c.ik || "").slice(0, 14).toUpperCase(); return k || ("n:" + String(c.name || "").toLowerCase().replace(/[^\p{Alphabetic}\p{N}]+/gu, "")); };
  const same = sameConfidenceHit;
  const groupOf = list => list.reduce((gs, c) => { const hit = gs.filter(x => x.some(m => same(m, c))), rest = gs.filter(x => !hit.includes(x)); return [...rest, [...hit.flat(), c].sort((a, b) => list.indexOf(a) - list.indexOf(b))]; }, []).sort((a, b) => list.indexOf(a[0]) - list.indexOf(b[0]));   // groups of one compound, in list order; a candidate that links groups merges them
  function ranked(cands, field) { return [...(cands || [])].filter(c => c && c[field] != null).sort((a, b) => b[field] - a[field]); }
  // lead of the first candidate over the first one with another structure (∞ when there is none)
  function marginOf(list, field) {
    if (!list.length) return null; const o = list.slice(1).find(c => !same(list[0], c));
    return o ? list[0][field] - o[field] : Infinity;
  }

  /** input: { cands: [{name, ik, smiles, ent, cos, shared, dprec (ppm), nlib, lib, q}], analogs: [{name, mcos, matched, delta}], nScans, std: {drt, ent, cos, dprec, name} | null, suspect: {name, matched} | null, formulaUnique } → { proposed, decided: null, why, best, gates, lines, decisive, std } */
  function assess(input, name, T) {
    const P = profile(name), TT = T || thresholds(name), inp = input || {};
    const sf = (P.gates.find(g => g.id === "score") || { field: "ent" }).field, list = ranked(inp.cands, sf), best = list[0] || null;
    const res = /** @type {Record<string, any>} */ ({ proposed: P.without_proofs, decided: null, why: "none", best, gates: [], lines: [], decisive: "", std: null, profile: name || profileName() });
    const fin = (lv, why, decisive) => { res.proposed = lv; res.why = why; res.decisive = decisive; return res; };
    const nm = c => c.name || "?", lb = c => (c.lib ? " " + c.lib : "");
    if (inp.std && P.standard.length) {                // level 1 only with the standard marked by the user
      const vals = { drt: inp.std.drt, ent: inp.std.ent ?? inp.std.cos, ppm: inp.std.dprec };
      res.std = P.standard.map(g => evalGate(stdGate(g, inp.std), vals, TT));
      if (res.std.every(x => x.ok)) { res.lines = res.std.map(x => x.txt); return fin("1", "standard", t("lv.dec.1", { name: inp.std.name || "" })); }
    }
    if (best) {
      const vals = { ent: best.ent, cos: best.cos, shared: best.shared, ppm: best.dprec, nlib: best.nlib, nScans: inp.nScans ?? 1, margin: marginOf(list, "ent"), marginCos: marginOf(list, "cos") };
      res.gates = P.gates.map(g => evalGate(g, vals, TT)); res.lines = res.gates.map(g => g.txt);
      if (best.q != null && isFinite(best.q)) res.lines.push(t("lv.decoyq", { q: num(best.q, 2) }));  // target-decoy q, always with its lower-bound note
      const bad = res.gates.filter(g => !g.ok), srcBad = bad.filter(g => g.role === "source"), conf = bad.filter(g => g.role === "confirm"), fl = g => g.map(x => x.txt).join("; ");
      if (!bad.length) return P.cap ? fin(P.cap, "tetto", t("lv.dec.tetto", { name: nm(best), lib: lb(best), lv: tag(P.cap) })) : statesStructure(best, list) ? fin("2a", "2a", t("lv.dec.2a", { name: nm(best), lib: lb(best) })) : fin("3a", "no_structure", t("lv.dec.3nostr", { name: nm(best), lib: lb(best) }));
      if (!srcBad.length) return fin("3a", "confirm", t("lv.dec.3conf", { name: nm(best), lib: lb(best), gates: fl(conf) }));
      if (P.provisional && best[P.provisional.field] >= TT[P.provisional.threshold]) return fin("3a", "provvisorio", t("lv.dec.3prov", { name: nm(best), lib: lb(best), gates: fl(srcBad) })); if (fewPeaks(best, TT)) return fin("3a", "few_peaks", t("lv.dec.3few", { name: nm(best), lib: lb(best), n: best.shared, of: best.nlib, pct: Math.round(best.explained * 100) })); if (noisyMatch(best, srcBad, TT)) return fin("3a", "noisy", t("lv.dec.3noise", { name: nm(best), lib: lb(best), ent: num(best.ent, 2), clean: num(best.entDn, 2) }));
    }
    const sp = suspectFragments(inp.suspect, P, TT); if (sp) { res.suspect = sp; return fin("3a", "suspect_fragments", t("lv.dec.3susp", { name: nm(sp), n: sp.matched })); }
    const an = ranked(inp.analogs, "mcos")[0];
    if (an && TT.analog_mcos_min != null && an.mcos >= TT.analog_mcos_min) {
      res.analog = an; return fin("3b", "analogo", t("lv.dec.3an", { name: nm(an), cos: num(an.mcos, 2), delta: (an.delta >= 0 ? "+" : "−") + num(Math.abs(an.delta), 4) }));
    }
    if (best) {
      const g = res.gates.filter(x => !x.ok).sort((a, b) => (a.role === "source" ? 0 : 1) - (b.role === "source" ? 0 : 1))[0];
      res.nearest = best; res.decisive = t("lv.dec.none", { name: nm(best), gate: g ? g.txt : "" });
    }
    if (inp.formulaUnique && P.without_proofs === "5") return fin("4", "formula", t("lv.dec.4"));
    res.proposed = P.without_proofs; res.why = best ? "none" : "empty";
    if (!best) res.decisive = t(P.without_proofs === "5" ? "lv.dec.5" : "lv.dec.0");
    return res;
  }
  // the chemist's decision: 2b only by the chemist (the programme never assigns it), from 2a, 3a, 3b or 4; refused on 5 and 0; 1 only when a standard was marked
  function decide(res, lv) {
    if (lv === "" || lv == null) { res.decided = null; return { ok: true }; }
    if (!ORDER.includes(lv)) return { ok: false, msg: t("lv.refuse.unknown") };
    if (lv === "2b" && !["2a", "3a", "3b", "4"].includes(res.proposed)) return { ok: false, msg: t("lv.refuse.2b", { lv: tag(res.proposed) }) };
    if (lv === "1" && !res.std) return { ok: false, msg: t("lv.refuse.1") };
    res.decided = lv; return { ok: true };
  }
  // the level written in the lists: the decision when there is one
  const shown = res => res.decided || res.proposed;
  const cls = lv => "lv-" + String(lv);
  // the label of the Schymanski scale (L2a, L3b): never the bare digit, which would be confused with the prediction scale «Prev. N»
  const tag = lv => "L" + String(lv);
  const name = lv => t(`lv.name.${lv}`);
  const sentence = lv => t("lv.sentence", { lv: tag(lv), name: name(lv) });  // «Candidate · level 2a», never «it is X»
  const rank = lv => ORDER.indexOf(lv);
  return { names, profile, profileName, thresholds, setThreshold, reset, exportState, importState, assess, decide, shown, cls, tag, name, sentence, rank, ikKey, same, groupOf, marginOf, data: D, ORDER };
})();
if (typeof window !== "undefined") window.LIVELLI = LIVELLI;
if (typeof module !== "undefined") module.exports = LIVELLI;
