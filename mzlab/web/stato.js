// @ts-strict
"use strict";
// Page state: the objects E (files and panels), S (view, session), ST (file list, methods), NB (notebook), and the only places that write
// E.tab, E.cur, E.active, E.panels, S.view and S.adding (tools/controlla.py refuses direct writes elsewhere). Classic script, loaded first.
// Every transition fires "stato:cambiato" on document ({motivo, ...}); STATO.verifica() lists the broken invariants (tests_e2e/lib.py ready()).
const E = { files: /** @type {any[]} */ ([]), panels: /** @type {any[]} */ ([]), seq: 1, key: "", cur: 0, browse: false, z: 10, tab: "full" };
const NB = { ui: null, session: null };   // notebook: state of the interface (+ drawing, see draw.js)
// addresses of the views: #/data, #/flow, #/draw
const VIEW_HASH = { data: "data", flow: "flow", draw: "draw" }, HASH_VIEW = { data: "data", flow: "flow", draw: "draw" };
const hashView = () => { const m = /^#\/(\w+)/.exec(location.hash); return m && Object.hasOwn(HASH_VIEW, m[1]) ? HASH_VIEW[m[1]] : null; };
const S = { view: hashView() || "data", sess: null, adding: false, opening: false, ref: { on: {}, k: "auto", factor: 1, norm: "none", istd: "", rttol: 0.1, clip: false } };
// order: the names of the rows of the sample table in the order the user gave them by dragging (undefined = the automatic order)
const ST = { files: [], methods: [], order: /** @type {string[] | undefined} */ (undefined) };

const STATO = (() => {
  const emit = (motivo, d) => document.dispatchEvent(new CustomEvent("stato:cambiato", { detail: { motivo, ...d } }));
  return {
    /** E.cur = the file k shown (sibling files, browse and the file list follow in the caller). */
    file(k, motivo) { E.cur = k; emit(motivo, { file: k }); return k; },
    /** E.tab = the experiment type of the current file (setTab in tabs.js is the switch: it also restores the layout of the type). */
    scheda(t, motivo) { E.tab = t; emit(motivo, { scheda: t }); return t; },
    /** Runs fn with E.tab = t and puts the tab back (building the starting layout of a tab that is not shown). */
    conScheda(t, fn, motivo) { const save = E.tab; STATO.scheda(t, motivo); try { return fn(); } finally { STATO.scheda(save, motivo); } },
    attiva(p, motivo) { E.active = p; emit(motivo, { pannello: p && p.id }); return p; },
    pannelli(lista, motivo) { E.panels = lista; emit(motivo, {}); return lista; },
    aggiungi(p, motivo) { E.panels.push(p); emit(motivo, { pannello: p.id }); return p; },
    rimuovi(p, motivo) { E.panels = E.panels.filter(x => x !== p); emit(motivo, { pannello: p.id }); },
    vista(v, motivo) { S.view = v; emit(motivo, { vista: v }); return v; },
    aggiunta(on, motivo) { S.adding = !!on; emit(motivo, { aggiunta: !!on }); return S.adding; },
    /** S.opening = the work area is shown while the ticked files of the loading table are read (the skeleton #opening sits inside it). */
    apertura(on, motivo) { S.opening = !!on; emit(motivo, { apertura: !!on }); return S.opening; },
    /** Broken invariants, as a list of sentences (empty = consistent). */
    verifica() {
      const r = [];
      if (E.active && !E.panels.includes(E.active)) r.push("E.active is not in E.panels");
      if (E.files.length && !(E.cur >= 0 && E.cur < E.files.length)) r.push("E.cur outside E.files: " + E.cur);
      E.panels.forEach(p => { if (p.el && p.el.style.display === "none") r.push("panel " + p.id + " hidden while all experiments are shown together"); });
      // an MS2 pair draws a file that holds its precursor (cleanupOrphanPanels keeps it so), else it is blank
      if (typeof shownFor === "function" && typeof ms2Holds === "function" && !E.pending?.length) E.panels.forEach(p => {
        if (p.tab === ESP.ms2 && p.type === "chrom" && p.prec != null && p.prec !== "" && E.files.some(f => f.vis && !f.gone) && !shownFor(p).some(f => !f.gone && ms2Holds(f, p.prec)))
          r.push("MS2 pair " + p.prec + " draws no file that holds its precursor");
      });
      return r;
    },
  };
})();
