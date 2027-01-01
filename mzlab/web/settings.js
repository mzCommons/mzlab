// @ts-strict
"use strict";
// Settings gear: one flat list (theme, font, chart colours, contrast, motion, XIC lens), then data and app groups. Classic script, loaded after explore.js/tabs.js
// (uses UIP, PALS, setPal, paintFiles, Q, redrawAll from there). Everything is stored in localStorage inside try/catch: it may be blocked
// (private window, strict settings) and the page must work without it.
const UIP_TONES = ["slate", "paper", "sage", "day", "lavender", "graphite"];      // the light tints, six at most, in the order of the panel: Slate is the default (a saved Sky, now removed, opens as Slate), "day" is Daylight
const TONE_V = 2;      // saved with the tint: older settings are moved once to Slate
const UIP_KEY = NOMI.KEY("prefs"); // kept from the old name: renaming it would lose the users' data
const uipRead = k => { try { return localStorage.getItem(k); } catch (e) { return null; } };
loadScript("pbar.js");   // the shared panel bar: always on
let a11yMem = /** @type {any} */ (null);          // choices the storage refused: they must not be undone at the next media event
function a11yRead() { return a11yMem ? { ...a11yMem } : lsObj(NOMI.KEY("a11y")); }  // a copy: callers mutate it before COMMANDS.run takes its snapshot
/** @param {any} o the saved a11y choices @returns {boolean} high contrast: the app's own switch when it was touched, else the system's «more contrast» / forced colours */
function a11yHighContrast(o) {
  if (o.bg === "hc") return true;
  if (o.bg !== undefined) return false;                 // switched off on purpose: the override wins
  const m = /** @type {any} */ (window).matchMedia;
  return !!m && (matchMedia("(prefers-contrast: more)").matches || matchMedia("(forced-colors: active)").matches);
}
function a11yApply(o) {
  const r = document.documentElement;
  if (o.font) r.setAttribute("data-a11y-font", o.font); else r.removeAttribute("data-a11y-font");
  const sz = ["sm", "lg", "xl"].includes(o.size) ? o.size : "";      // text size: the CSS reads the attribute (--tz), the canvas labels read QTZ
  if (sz) r.setAttribute("data-a11y-size", sz); else r.removeAttribute("data-a11y-size");
  const z = ({ sm: 0.9, lg: 1.15, xl: 1.3 }[sz] || 1) * (window.MZLAB_DESKTOP ? 1.15 : 1.12);      // «Normal» is two notches larger than 13 px (owner, Dec 2026: 1.08 still read small) (screens that are not very sharp); the desktop app starts a little larger still
  window.QTZ = z; r.style.setProperty("--tz", String(z));
  if (a11yHighContrast(o)) r.setAttribute("data-a11y-bg", "hc"); else r.removeAttribute("data-a11y-bg");
  const rm = /** @type {any} */ (window).matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (rm) r.setAttribute("data-a11y-reduce", ""); else r.removeAttribute("data-a11y-reduce");      // the system setting only (no switch of its own: an old stored «motion» is ignored)
}
function a11yWrite(o) {
  a11yMem = null;      // saved: the next read takes the record, with what another tab has chosen meanwhile
  try { localStorage.setItem(NOMI.KEY("a11y"), JSON.stringify(o)); } catch (e) { a11yMem = o; /* storage blocked: the setting applies now and is not remembered */ }
  a11yApply(o);
}
if (/** @type {any} */ (window).matchMedia) for (const q of ["(prefers-contrast: more)", "(forced-colors: active)", "(prefers-reduced-motion: reduce)"]) matchMedia(q).addEventListener("change", () => {      // the system setting changes while the page is open
  const r = document.documentElement, before = r.hasAttribute("data-a11y-bg");
  a11yApply(a11yRead());
  if (r.hasAttribute("data-a11y-bg") === before) return;
  const sw = /** @type {HTMLInputElement | null} */ (document.getElementById("uip-hc")); if (sw) sw.checked = !before;      // an open Settings box shows the effective state
  if (typeof redrawAll === "function") redrawAll();                                                                    // the charts read their colours only while drawing
});
window.QA11Y = window.QA11Y || { read: a11yRead, apply: a11yApply, write: a11yWrite };
// calibration standards (MRM): one orange hue by concentration (used by paintFiles in explore.js)
const STD_SEQ_LIGHT = ["#fdae6b", "#e6550d", "#a63603", "#5a1d02"];     // one orange hue, light (low concentration) to dark (high) on white
const STD_SEQ_DARK  = ["#ffedd5", "#fed7aa", "#fba94b", "#f97316", "#ff5722"]; // luminous peach to bright orange/coral on dark
function stdColor(u) {                                       // u in 0..1
  const seq = isDark() ? STD_SEQ_DARK : STD_SEQ_LIGHT;
  const x = u * (seq.length - 1), i = Math.min(Math.floor(x), seq.length - 2), f = x - i;
  const c = h => [1, 3, 5].map(k => parseInt(h.slice(k, k + 2), 16)), A = c(seq[i]), B = c(seq[i + 1]);
  return "#" + A.map((v, k) => Math.round(v + (B[k] - v) * f).toString(16).padStart(2, "0")).join("");
}
let uipOpeningAnimation = true;
function uipSetOpening(/** @type {boolean} */ on) {
  if (uipOpeningAnimation === on) return;
  uipOpeningAnimation = on;
  syncWork();
}
function uipLoad() {
  QA11Y.apply(QA11Y.read());
  try { const o = JSON.parse(uipRead(UIP_KEY) || "{}"); uipOpeningAnimation = o.openingAnimation !== false;
    if (["auto", "light", "dark"].includes(o.theme)) UIP.theme = o.theme; if (o.tv === TONE_V && UIP_TONES.includes(o.tone)) UIP.tone = o.tone;   /* settings saved before tone version 2 move once to the new default tint (Slate) */ if (typeof o.pal === "string" && Object.hasOwn(PALS, o.pal) && (o.v >= 2 || o.pal !== "time")) { UIP.pal = o.pal; UIP.palAuto = false; }   /* before v2 "time" was the default, not a choice; removed palettes (high contrast, rainbow) fall back to the automatic one */ if (o.xicLens === false) UIP.xicLens = false; if (o.uvLens === false) UIP.uvLens = false; if (o.xicFull === true) UIP.xicFull = true;  if (o.hrPpm >= 1 && o.hrPpm <= 50) UIP.hrPpm = +o.hrPpm; if ([3, 4, 5].includes(o.hrDec)) UIP.hrDec = o.hrDec; } catch (e) { /* corrupt value: defaults */ }
  setPal(UIP.pal);
}
/** @returns {Record<string, any>} */
function uipValues() {
  const o = { v: 2, theme: UIP.theme }; if (!UIP.palAuto) o.pal = UIP.pal;      // no stored palette = automatic
  if (!UIP.xicLens) o.xicLens = false; if (!UIP.uvLens) o.uvLens = false; if (UIP.xicFull) o.xicFull = true; o.tone = UIP.tone; o.tv = TONE_V;
  if (UIP.hrPpm !== 5) o.hrPpm = UIP.hrPpm; if (UIP.hrDec !== 4) o.hrDec = UIP.hrDec;         // high resolution: only what differs from the defaults
  if (!uipOpeningAnimation) o.openingAnimation = false;
  return o;
}
// Compare against this tab's last choices, not the merged record from another tab.
/** @type {Record<string, any>} */ let uipPrevious;
function uipSave(reset = false) {
  const current = uipValues();
  let next = current;
  if (!reset) {
    try {
      const stored = JSON.parse(uipRead(UIP_KEY) || "null");
      if (stored?.v === current.v && stored.tv === current.tv) {
        next = stored;
        for (const key of new Set([...Object.keys(uipPrevious), ...Object.keys(current)])) {
          if (current[key] !== uipPrevious[key]) next[key] = current[key];
        }
      }
    } catch { /* replace a damaged record with the current choices */ }
  }
  try { localStorage.setItem(UIP_KEY, JSON.stringify(next)); uipPrevious = current; }
  catch { /* the choices still apply in this tab */ }
}
// the preferences (theme, colours, reading, high-resolution options) are one undoable action (commands.js)
COMMANDS.handler("app.settings", {
  read: () => JSON.stringify([UIP.theme, UIP.pal, UIP.hrPpm, UIP.hrDec, QA11Y.read(), UIP.xicLens, UIP.tone, UIP.palAuto, UIP.xicFull, UIP.uvLens, uipOpeningAnimation]),
  apply: (_p, snap) => {
    const [theme, pal, hrPpm, hrDec, a11y, xicLens, tone, palAuto, xicFull, uvLens, openingAnimation] = JSON.parse(snap);
    uipSetOpening(openingAnimation !== false);
    Object.assign(UIP, { theme, pal, palAuto: palAuto !== false, hrPpm, hrDec, xicLens: xicLens !== false, tone: tone || "day", xicFull: xicFull === true, uvLens: uvLens !== false }); QA11Y.write(a11y); uipSave(); uipApply();
    CACHE.clear(); SC.m.clear(); SC.n.clear();
    const open = Q("#uipset"), btn = Q("#np-set"); if (open && btn) { uipDismiss?.(); uipOpen(btn); }
  },
});
/** @param {() => void} f */
const uipDo = f => COMMANDS.run("app.settings", COMMANDS.GLOBAL, f);
function uipApply() {
  const r = document.documentElement;
  if (UIP.theme === "auto") r.removeAttribute("data-theme"); else r.setAttribute("data-theme", UIP.theme);
  if (UIP.tone && UIP.tone !== "day") r.setAttribute("data-tone", UIP.tone); else r.removeAttribute("data-tone");
  if (typeof setPal === "function") setPal(UIP.pal);
  if (typeof paintFiles === "function" && typeof E !== "undefined") {
    paintFiles();
    if (E.files && E.files.length && typeof renderFileList === "function") renderFileList();
  }
  if (typeof redrawAll === "function") redrawAll();           // canvases read the colours from the CSS variables
}
if (typeof window !== "undefined" && window.matchMedia) {
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (UIP.theme === "auto") uipApply();
  });
}

// «Riduci ogni picco a un solo punto»: every profile file at low resolution gets a copy `<name>.centroidi.mzML` next to it (the original is not changed); the copy is loaded like any file
const CEN_EXT = /\.centroidi\.mzML$/i;
function centroidTargets() {
  const all = typeof ST !== "undefined" && ST.files || [], have = new Set(all.map(f => f.name));
  return all.filter(f => !f.gone && f.spectrum_mode === "profile" && !f.hr_profile && /\.mzML$/i.test(f.name) && !CEN_EXT.test(f.name) && !have.has(f.name.replace(/\.mzML$/i, ".centroidi.mzML")));
}
async function centroidAll(btn, stop, st, refresh) {
  const rb = window.MZLAB_RUST_READY ? await window.MZLAB_RUST_READY : null;
  const list = centroidTargets();
  if (!rb || !rb.convertCentroids || !list.length) return;
  const sizeOf = f => f.size || 0;
  const ask = I18N.t("settings.cen.ask", { n: list.length, size: (list.reduce((a, f) => a + sizeOf(f), 0) / 1e6).toFixed(0) + " MB" });
  if (typeof yesno === "function" && !(await yesno(ask))) return;
  const ctl = new AbortController(); let made = 0, failed = 0;
  btn.disabled = true; stop.hidden = false; stop.onclick = () => ctl.abort();
  for (let i = 0; i < list.length && !ctl.signal.aborted; i++) {
    const f = list[i], name = f.name.replace(/\.mzML$/i, ".centroidi.mzML");
    const line = frac => { st.textContent = I18N.t("settings.cen.run", { n: i + 1, m: list.length, name: f.name }) + (frac >= 0 ? " " + Math.floor(100 * frac) + " %" : ""); };
    line(-1);
    try {
      const blob = await rb.convertCentroids(f.name, sizeOf(f), p => { if (p.scansTotal) line(p.scans / p.scansTotal); }, ctl.signal);
      if (blob) { await upload([new File([blob], name, { type: "application/xml" })], "data"); made++; }
    } catch (e_) { const e = /** @type {Lanciato} */ (e_);
      if (e && e.cancelled) break;
      failed++; st.textContent = I18N.t("settings.cen.fail", { name: f.name });
    }
  }
  stop.hidden = true; btn.disabled = false;
  if (!failed) st.textContent = ctl.signal.aborted ? I18N.t("settings.cen.stopped", { n: made }) : I18N.t("settings.cen.done", { n: made });
  refresh();
}

// Bottom of the data group: the centroid command (browser only)
function uipReset(d) {
  const cen = d.querySelector("#uip-cen");
  if (cen) cen.onclick = () => centroidAll(cen, d.querySelector("#uip-cen-x"), d.querySelector("#uip-cen-st"), () => {});
}

// Administrator mode (5 clicks on the logo): the exit row shows only while it is on; 
function uipAdminOn() { try { return localStorage.getItem(NOMI.KEY("admin")) === "1"; } catch (_) { return false; } }

// Profile of the program, never a setting: «research» (the assistant can be turned on) when the administrator mode is on or in the desktop app; else «demo» while UIP_DEMO is true (only the
// Flow page offers «Try assistant» of the public demo, fixed settings in llm/llm-demo.js; Theory, Practice and Data have no element of it), else «course» (no element, nothing downloaded).
// A plain string left under `mzlab.profile` by an old explicit profile choice is dropped; the key holds the JSON state of the time profile (profilo.js), which is left alone.
const UIP_DEMO = true;      // D2: false switches the public demo of the assistant off for every visitor
function uipProfile() { return uipAdminOn() || window.MZLAB_DESKTOP ? "research" : UIP_DEMO ? "demo" : "course"; }
try { const v = localStorage.getItem(NOMI.KEY("profile")); if (v && v[0] !== "{") localStorage.removeItem(NOMI.KEY("profile")); } catch (_) { /* blocked */ }

// known contaminants on HR spectra: off by default; on only if explicitly turned on (read from the same key as liste.js, which may not be loaded yet)
function uipContOn() { try { return localStorage.getItem(NOMI.KEY("contaminants.on")) === "true"; } catch (_) { return false; } }

// --- settings panel (shared pieces in impostazioni-comp.js)
const UIP_GROUP_KEY = id => NOMI.KEY("set." + id);
function uipGroupOpen(id, dflt) { try { const v = localStorage.getItem(UIP_GROUP_KEY(id)); return v === null ? dflt : v === "1"; } catch (_) { return dflt; } }
function uipRestore() {            // theme, colours, reading and high-resolution options go back to the factory values; files and sessions are never touched
  uipDo(() => { Object.assign(UIP, { theme: "light", tone: "slate", pal: "file", palAuto: true, hrPpm: 5, hrDec: 4, xicLens: true, uvLens: true, xicFull: false }); uipSetOpening(true); QA11Y.write({}); });
  uipSave(true); uipApply();
}
/** the button of the window that connects the AI apps of this computer (ai-apps.js); grey on the site, with the reason */
function aiAppsRow(T, esc) {
  const app = !!window.MZLAB_DESKTOP, tip = T(app ? "aiapps.open.tip" : "aiapps.open.site");
  return `<div class="imp-fld imp-solo"><button id="uip-aiapps" type="button" title="${esc(tip)}"${app ? ' aria-haspopup="dialog"' : ' aria-disabled="true" style="opacity:.45;cursor:default"'}>${T("aiapps.open")}</button></div>`;
}
/** @type {(() => void) | null} */ let uipDismiss = null;
function uipOpen(btn) {
  // Desktop actions can remove the panel directly. Only a live panel makes this a toggle.
  if (uipDismiss) { const open = Q("#uipset"); uipDismiss(); if (open) return; }
  const C = window.IMPCOMP, T = (k, p) => I18N.t(k, p), esc = C.esc;
  const mem = window.MZLAB_RUST && window.MZLAB_RUST.budgetRow && uipAdminOn() ? window.MZLAB_RUST.budgetRow() : null;      // memory budget of the engine: only a read-only record, in the administrator's diagnostics
  const files = typeof E !== "undefined" && E.files ? E.files : [], hr = files.some(f => window.HR && HR.isHr(f)), a11y = QA11Y.read();
  const d = document.createElement("div"); d.id = "uipset"; d.className = "impset"; d.setAttribute("role", "dialog"); d.setAttribute("aria-label", T("settings.title"));
  const pals = ["file", ...Object.keys(PALS).filter(k => k !== "file")].map(k => `<option value="${k}">${I18N.t(`settings.pal.${k}`)}</option>`).join("");
  const fld = (label, tip, inner) => `<div class="imp-fld" title="${esc(tip)}"><span>${label}</span>${inner}</div>`;
  // One flat list (no group headings), in order of use: Theme and Font as tile groups (radiogroups with a visible label), then rows with the control on the right.
  const theme = C.section(T("settings.theme"), C.opts("seg3", C.radios("uip-th", [["auto", T("settings.theme.auto")], ["light", T("settings.theme.light")], ["dark", T("settings.theme.dark")]], UIP.theme, "seg"), T("settings.theme.tip"), "uip-th-l"), "uip-th-l");
  const tone = C.section(T("settings.tone"), C.opts("f3", C.radios("uip-tone", UIP_TONES.map(t => [t, I18N.t(`settings.tone.${t}`)]), UIP.tone, "tone"), T("settings.tone.tip"), "uip-tone-l"), "uip-tone-l");
  const font = C.section(T("settings.font.label"), C.opts("f3", C.radios("uip-font", [["", T("settings.font.default"), T("settings.font.default.tip")], ["atkinson", T("settings.font.atkinson"), T("settings.font.atkinson.tip")], ["dyslexic", T("settings.font.dyslexic"), T("settings.font.dyslexic.tip")]], a11y.font || "", "font"), "", "uip-font-l"), "uip-font-l");
  const size = C.section(T("settings.size.label"), C.opts("f4", C.radios("uip-size", [["sm", T("settings.size.sm")], ["", T("settings.size.default")], ["lg", T("settings.size.lg")], ["xl", T("settings.size.xl")]], a11y.size || "", "font"), T("settings.size.tip"), "uip-size-l"), "uip-size-l");
  const rows = `<div class="imp-fld imp-pal" title="${esc(T("settings.pal.title"))}"><label for="uip-pal"><span class="ic">${C.GICON.pal}</span>${T("settings.pal.label")}</label><select id="uip-pal">${pals}</select></div>`
    + C.sw(T("settings.hc.label"), T("settings.hc.tip") + (a11y.bg === undefined ? " " + T("settings.hc.system") : ""), 'id="uip-hc"', document.documentElement.hasAttribute("data-a11y-bg"), "hc")
    + C.sw(T("settings.opening.label"), T("settings.opening.tip"), 'id="uip-opening-animation"', uipOpeningAnimation, "play");
  const list = `<div class="imp-list" id="uip-list">${theme}${tone}${font}${size}<div class="imp-rows">${rows}</div></div>`;
  const cen = window.MZLAB_BROWSER && typeof centroidTargets === "function" && centroidTargets().length
    ? `<div class="imp-fld"><button id="uip-cen" type="button" title="${esc(T("settings.cen.title"))}">${T("settings.cen.btn")}</button><button id="uip-cen-x" type="button" title="${esc(T("settings.cen.stop.tip"))}" hidden>${T("settings.cen.stop")}</button></div><div class="hint" id="uip-cen-st" role="status" aria-live="polite"></div>` : "";
  const dataItems = [
    ...(hr ? [fld(T("settings.hrPpm"), T("settings.hrPpm.title"), `<input id="uip-ppm" data-num="1:50" value="${UIP.hrPpm}" style="width:64px" aria-label="${esc(T("settings.hrPpm"))}">`),
      fld(T("settings.hrDec"), T("settings.hrDec.title"), `<input id="uip-hdec" data-num="3:5 i" value="${UIP.hrDec}" style="width:56px" aria-label="${esc(T("settings.hrDec"))}">`)] : []), cen];
  const prof = uipProfile();
  // desktop app: only what a user acts on. Libraries from external sources moved to the Libraries window, the kept indexes have their own cap and go with «Forget everything»
  const appItems = [window.DESKUPD ? DESKUPD.row() : "", window.DESKDEF ? DESKDEF.row() : ""];
  const flat = (id, icon, title, items) => C.flatOrRow(id, icon, T(title), items);          // a fold or a title only for a real group of several controls
  const grp = (id, icon, title, body, dflt, tip) => body ? C.group(id, icon, T(title), body, uipGroupOpen(id, dflt), T(tip)) : "";
  d.innerHTML = `<div class="a-hd"><h2>${T("settings.title")}</h2><button type="button" class="x" id="uip-x" aria-label="${esc(T("settings.close"))}" title="${esc(T("settings.close.tip"))}"></button></div>`
    + list + flat("uip-g-data", "data", "settings.g.data", dataItems) + flat("uip-g-app", "app", "settings.g.app", appItems)
    + (prof === "research" && window.FEATURES && FEATURES.flow ? grp("uip-g-llm", "app", "llm.g", '<div id="uip-llm"></div>' + aiAppsRow(T, esc), false, "llm.g.tip") : "") + grp("uip-g-diag", "cont", "settings.g.diag", mem ? mem.html : "", false, "settings.g.diag.tip")
    + `<div class="row"><button type="button" id="uip-reset" title="${esc(T("settings.reset.title"))}">${T("settings.reset")}</button><button type="button" id="uip-wipe" title="${esc(T(window.MZLAB_DESKTOP ? "reset.all.tipApp" : "reset.all.tip"))}">${T("reset.all.btn")}</button></div>`;
  document.body.appendChild(d);
  d.querySelectorAll("details.imp-g").forEach(g => g.addEventListener("toggle", () => { try { localStorage.setItem(UIP_GROUP_KEY(g.id), /** @type {HTMLDetailsElement} */ (g).open ? "1" : "0"); } catch (_) { /* not remembered */ } }));
  if (window.DESKUPD) DESKUPD.bind(d);
  if (window.DESKDEF) DESKDEF.bind(d);
  if (mem) mem.bind(d);
  const on = (/** @type {string} */ sel, /** @type {string} */ ev, /** @type {(e: any) => void} */ fn) => { const el = d.querySelector(sel); if (el) el.addEventListener(ev, fn); };
  const radio = (/** @type {string} */ name, /** @type {(v: string) => void} */ fn) => d.querySelectorAll(`input[name="${name}"]`).forEach(r => r.addEventListener("change", e => { if (/** @type {HTMLInputElement} */ (e.target).checked) fn(/** @type {HTMLInputElement} */ (e.target).value); }));
  // an AI app starts a program of this computer: only the desktop app can register itself (the button is grey on the site, with the reason)
  on("#uip-aiapps", "click", () => { if (window.MZLAB_DESKTOP) loadScript("ai-apps.js").then(() => /** @type {any} */ (window).AIAPPS.open()); });
  const llmBox = /** @type {HTMLElement | null} */ (d.querySelector("#uip-llm"));
  if (llmBox) {         // only with the administrator mode (or in the desktop app), and only a switch: the module llm/ is fetched when the assistant is on or the user turns it on
    const go = (/** @type {boolean} */ turnOn) => import("./llm/llm-impostazioni.js").then(m => m.mount(llmBox, { C, T }, turnOn)).catch(() => { llmBox.textContent = T("err.llm.module"); });
    const wasOn = lsObj(NOMI.KEY("llm")).on === true;
    const html = C.sw(T("llm.on.label"), T("llm.on.title"), 'id="llm-on"', wasOn, "") + `<div class="hint" role="status">${T("llm.off.hint")}</div>`;
    llmBox.innerHTML = html;
    if (wasOn) go(false);
    else on("#llm-on", "change", e => { if (e.target.checked) go(true); });
  }
  radio("uip-th", v => { uipDo(() => { UIP.theme = v; }); uipSave(); TEMASOFT.run(uipApply); });
  radio("uip-tone", v => { uipDo(() => { UIP.tone = v; }); uipSave(); TEMASOFT.run(uipApply); });
  radio("uip-size", v => { const c = QA11Y.read(); c.size = v; uipDo(() => QA11Y.write(c)); if (typeof redrawAll === "function") redrawAll(); window.dispatchEvent(new Event("resize")); });
  radio("uip-font", v => { const c = QA11Y.read(); c.font = v; uipDo(() => QA11Y.write(c)); });
  on("#uip-hc", "change", e => { const c = QA11Y.read(); c.bg = e.target.checked ? "hc" : ""; uipDo(() => QA11Y.write(c)); if (typeof redrawAll === "function") redrawAll(); });
  on("#uip-opening-animation", "change", e => { uipDo(() => { uipSetOpening(e.target.checked); }); uipSave(); });
  const pal = /** @type {HTMLSelectElement} */ (d.querySelector("#uip-pal")); pal.value = UIP.pal;
  pal.onchange = () => { uipDo(() => { UIP.palAuto = false; setPal(pal.value); }); uipSave(); uipApply(); };              // applied at once: file colours, lists, legends, every graph
  uipReset(d);
  const hrChanged = () => {
    uipSave(); CACHE.clear(); SC.m.clear(); SC.n.clear();
    if (typeof renderFileList === "function" && E.files.length) renderFileList();
    if (typeof redrawAll === "function") redrawAll();
  };
  on("#uip-ppm", "change", e => { uipDo(() => { UIP.hrPpm = Math.min(50, Math.max(1, CAMPI.num(e.target.value) || 5)); }); e.target.value = UIP.hrPpm; hrChanged(); });
  on("#uip-hdec", "change", e => { uipDo(() => { UIP.hrDec = Math.min(5, Math.max(3, Math.round(CAMPI.num(e.target.value) || 4))); }); e.target.value = UIP.hrDec; hrChanged(); });
  // Keyboard-only visits may never send another pointerdown to release the closed window.
  const dismiss = () => {
    stopOutside(); document.removeEventListener("keydown", escape);
    window.CLOSABLE?.remove(d); d.remove(); uipDismiss = null;
  };
  uipDismiss = dismiss;
  const close = () => { dismiss(); if (btn.isConnected) btn.focus(); };
  const escape = (/** @type {KeyboardEvent} */ e) => { if (d.isConnected && e.key === "Escape" && !document.querySelector("dialog:modal")) close(); };
  document.addEventListener("keydown", escape);
  on("#uip-reset", "click", () => { uipRestore(); dismiss(); uipOpen(btn); });
  on("#uip-wipe", "click", () => QQRESET.forgetAll());
  on("#uip-x", "click", close); window.CLOSABLE?.add(d, close, btn);
  // Tab stays in the open panel (it goes round): outside, the focus would go under it, where Esc does not close it
  d.addEventListener("keydown", e => {
    const l = [...d.querySelectorAll("button,input,select,summary")].filter(x => !x.disabled && x.offsetParent && (x.type !== "radio" || x.checked)), end = l[e.shiftKey ? 0 : l.length - 1];
    if (e.key === "Tab" && document.activeElement === end) { e.preventDefault(); l[e.shiftKey ? l.length - 1 : 0].focus(); }
  });
  const stopOutside = closeOutside(d, e => TEMASOFT.busy() || btn.contains(e.target) || !!e.target.closest("dialog"), dismiss);
  (d.querySelector("input:checked") || d.querySelector("input,button")).focus();
}

uipLoad();
uipPrevious = uipValues();
(() => {
  const nav = Q("#nav"), b = document.getElementById("np-set") || document.createElement("button"); b.id = "np-set"; b.className = "ib gear"; b.title = I18N.t("settings.gear.title"); b.setAttribute("aria-label", I18N.t("settings.title"));
  b.innerHTML = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/></svg>';
  if (!b.isConnected) { const hq = Q("header .hq"); if (hq) hq.insertAdjacentElement("beforebegin", b); else nav.insertAdjacentElement("afterend", b); } b.onclick = e => {
    e.stopPropagation();
    uipOpen(b);
  };
  uipApply();
})();
