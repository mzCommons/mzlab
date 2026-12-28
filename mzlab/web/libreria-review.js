// @ts-check
// A review is an explicit local record for one query and one reference.
// Never change a method, a confidence level or a proposed identification.
const keyPrefix = "mzlab.library.review.v1.";
/** @param {Record<string, unknown>} data */
export function reviewTsv(data) {
  const values = Object.values(data).map(value => {
    const s = (value && typeof value === "object" ? JSON.stringify(value) : String(value ?? "")).replace(/[\t\r\n]/g, " ");
    return typeof value === "string" && /^\s*[=+@-]/.test(s) ? "'" + s : s;
  });
  return Object.keys(data).join("\t") + "\n" + values.join("\t") + "\n";
}

/** @param {HTMLElement} host @param {any} view @param {any} r */
export function reviewButton(host, view, r) {
  const t = I18N.t.bind(I18N);
  const trigger = document.createElement("button");
  trigger.type = "button";
  trigger.textContent = t("lw.review.open");
  trigger.dataset.review = "open";
  host.append(trigger);
  trigger.onclick = async () => {
    const { q, st } = view;
    const source = q.f;
    const scan = q.no ?? null;
    const ref = {
      file: source?.file?.name || (typeof source?.file === "string" ? source.file : source?.label) || null, scan, rtMin: q.rt ?? null,
      precursorMz: st.prec, polarity: q.pol, mode: st.sel.k === "an" ? "analog" : "identity",
      library: r.lib ?? null, accession: r.accession ?? null, version: r.version ?? null,
      name: r.name ?? null, formula: r.formula ?? null, adduct: r.type ?? null,
      inchiKey: r.ik ?? null, smiles: r.smiles ?? null, referenceMz: r.prec ?? null,
      tolerancePpm: st.sel.k === "an" ? null : st.v, fragmentDa: st.frag,
      thresholds: /** @type {any} */ (window).LIVELLI?.thresholds?.() ?? null   // the confidence cut-offs in force, as shown in the settings
    };
    trigger.disabled = true;
    try {
      const spectrum = [q.peaks, r.la?.mz ?? r.mz, r.la?.it ?? r.it];
      const bytes = new TextEncoder().encode(JSON.stringify([ref, spectrum]));
      const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
      if (!trigger.isConnected || !view.d.open) return;
      const id = Array.from(digest, x => x.toString(16).padStart(2, "0")).join("");
      const evidence = { entropy: r.ent ?? null, cosine: r.cos ?? null, modifiedCosine: r.mcos ?? null,
        shared: r.shared ?? r.matched ?? null, authors: r.authors ?? null, license: r.license ?? null, evidenceScope: r.scope ?? null };
      const levels = { proposedLevel: st.lv?.proposed ?? null, decidedLevel: st.lv?.decided || st.decided || null };   // the winner's level and the analyst's own, never merged
      const scope = { file: source || q, query: q.sid == null ? q : String(q.sid), library: r.libId || r.lib || r, reference: id };
      const subject = st.lv?.analog || st.lv?.best;
      editReview({ id, ...ref, ...evidence, ...rankOf(st, r), ...levels, ...isoOf(st),
        checks: st.lv?.gates ?? null, warnings: (st.sel.k === "an" ? st.an : st.res)?.flags ?? null,
        excludedPeaks: st.excludedPeaks ?? null,
        propertySources: Array.isArray(r.properties) ? r.properties.filter((/** @type {any} */ x) => x?.key && x.value != null)
          .map((/** @type {any} */ x) => ({key:x.key, source:x.source ?? null, conditions:x.conditions ?? null})) : null,
        proposalSubject: subject?.name ?? null, explained: r.explained ?? null, shifted: r.shifted ?? null,
        massError: r.dprec ?? null, massErrorUnit: r.dprec == null ? null : "ppm",
        isolationScope: st.iso?.isolationShare == null ? null : "aggregate" }, row => st.record?.(scope, row));
    } catch {
      view.msg(t("lw.review.error"));
    } finally { trigger.disabled = false; }
  };
}

// How much of the isolation window lay on the precursor (unknown stays null): part of the uncertainty a saved decision carries.
/** @param {any} st */
const isoOf = st => ({ isolationShare: null, isolationScans: null, isolationChimeric: null, isolationWindowAssumed: null, ...(st.iso || {}) });

// Where the candidate stands in the list and whether others score the same: the saved
// decision must show that the ranking left room for doubt. Unknown stays null.
/** @param {any} st @param {any} r */
function rankOf(st, r) {
  const list = st.sel.k === "an" ? st.an?.results : st.res?.results;
  const score = st.sel.k === "an" ? "mcos" : "ent";
  const i = Array.isArray(list) ? list.indexOf(r) : -1;
  if (i < 0 || typeof r[score] !== "number") return { rank: null, candidates: null, tiedWith: null, tiedIds: null, scoreName: null };
  const same = list.filter((/** @type {any} */ x) => x !== r && typeof x[score] === "number" && x[score].toFixed(3) === r[score].toFixed(3));
  const tiedIds = same.map((/** @type {any} */ x) => x.accession ?? x.ik ?? x.name ?? null).filter(Boolean).join(";");   // who else scores the same, so a tie stays visible after reopening
  return { rank: i + 1, candidates: list.length, tiedWith: same.length, tiedIds, scoreName: score };
}

/** @param {Record<string, any>} record @param {(row:Record<string, any>)=>void} savedRow */
function editReview(record, savedRow) {
  const t = I18N.t.bind(I18N);
  const key = keyPrefix + record.id;
  const previous = localStorage.getItem(key);
  const saved = previous === null ? null : JSON.parse(previous);
  if (previous !== null && (saved?.id !== record.id || typeof saved.note !== "string" ||
      !["reviewed", "provisional", "rejected"].includes(saved.status))) throw new Error("Invalid review");
  const dialog = document.createElement("dialog");
  dialog.className = "exdlg";
  dialog.setAttribute("aria-label", t("lw.review.title"));
  const heading = document.createElement("h3");
  heading.textContent = record.name || t("lw.review.title");
  const detail = document.createElement("p");
  detail.textContent = [record.file, record.accession, record.library].filter(Boolean).join(" · ");
  const state = document.createElement("select");
  state.setAttribute("aria-label", t("lw.review.status"));
  state.add(new Option(t("lw.review.provisional"), "provisional"));
  state.add(new Option(t("lw.review.reviewed"), "reviewed"));
  state.add(new Option(t("tr.dec.rejected"), "rejected"));
  state.value = saved?.status ?? "provisional";
  const note = document.createElement("textarea");
  note.placeholder = t("lw.review.notes");
  note.setAttribute("aria-label", note.placeholder);
  note.rows = 4;
  note.maxLength = 2000;
  note.style.cssText = "display:block;width:100%;box-sizing:border-box;margin:12px 0;resize:vertical;font:inherit";
  note.value = saved?.note ?? "";
  const msg = document.createElement("p");
  msg.setAttribute("role", "status");
  msg.textContent = t("lw.review.local");
  dialog.append(heading, detail, state, note, msg);
  const data = () => ({ ...record, status: state.value, note: note.value });
  const button = (/** @type {string} */ label, /** @type {() => void} */ fn) => {
    const b = document.createElement("button");
    b.type = "button"; b.textContent = label;
    b.onclick = fn; dialog.append(b, " ");
  };
  button(t("lw.review.save"), () => {
    try {
      if (localStorage.getItem(key) !== previous) { msg.textContent = t("lw.review.changed"); return; }
      const row = { ...data(), updated: new Date().toISOString() };
      localStorage.setItem(key, JSON.stringify(row));
      savedRow(row);
      dialog.close();
    } catch { msg.textContent = t("lw.review.error"); }
  });
  for (const ext of ["TSV", "JSON"]) button(ext, () => {
    const text = ext === "JSON" ? JSON.stringify(data(), null, 2) : reviewTsv(data());
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([text], { type: ext === "JSON" ? "application/json" : "text/tab-separated-values" }));
    a.download = "annotation." + ext.toLowerCase();
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  });
  button(t("lw.review.close"), () => dialog.close());
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
}
