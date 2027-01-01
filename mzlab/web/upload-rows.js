// @ts-check
// Progress rows of the side list: from the drop on, one grey row per file being read or converted (the state of CONVROWS: phase and percent; an error with «Retry» and «Details»;
// × cancels the file or closes its error), in the order of arrival, under the open files; a row goes when its file is open or set aside. While the loading runs, a line
// over the rows gives the count for a batch (timing is on the file name) and «Cancel» for the whole loading (CONVROWS.onCancel).
// renderFileList (explore.js) draws them with the list; every repaint and every new percent of CONVROWS refreshes them here.
"use strict";

const UPROWS = /** @type {any} */ ((() => {
  const T = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
  // the open files and the rows of the sample table, looked up once per repaint (a search per row grows with the square of the files)
  const known = () => ({ open: new Set(E.files.filter((/** @type {FileAperto} */ f) => !f.gone).map((/** @type {FileAperto} */ f) => f.file.split("#")[0])), listed: new Map(ST.files.map((/** @type {FileRiga} */ f) => /** @type {[string, FileRiga]} */ ([f.name, f]))) });
  // the files open when the list was last written: renderFileList waits a moment while files arrive, and until then the progress row of a file just opened stays (or its name would blink out).
  // All of them, also the ones that no row names: an open file given again changes nothing in the list, so nothing writes it again and its row would stay
  let inList = new Set();
  // a row read but not open yet stays until it opens (OPENNOW); a file set aside or not to be opened goes
  const shown = (/** @type {ConvRow} */ r, /** @type {ReturnType<typeof known>} */ now) => {
    if (r.state === "cancel") return false;
    if (r.state !== "fail" && now.open.has(r.name)) return !inList.has(r.name);
    if (r.state !== "done") return true;
    // its row can end a moment before the file is in the sample table and in the queue of OPENNOW: while the loading runs it stays
    const f = now.listed.get(r.name);
    return f ? f.use && f.kind in GORD && (UPBUSY > 0 || OPENNOW.busy() > 0) : UPBUSY > 0 && !isMethodFile(r.name);
  };
  const rows = (now = known()) => CONVROWS.rows.filter(r => shown(r, now)).sort((/** @type {ConvRow} */ a, /** @type {ConvRow} */ b) => CONVROWS.rank(a.name) - CONVROWS.rank(b.name));
  const pcOf = (/** @type {ConvRow} */ r) => r.state === "done" ? 100 : r.pc ?? r.bar ?? 0;      // queued (pc null): the bar keeps what is done
  const txt = (/** @type {ConvRow} */ r) => { const s = CONVROWS.short(r); return r.state === "done" ? T("files.up.opening") : s.txt + (s.num ? " " + s.num : ""); };
  // The count, the clock and the time left of the batch: the same for every row, so a repaint takes them once.
  function batchOf() {
    const rows = CONVROWS.rows, ms = Date.now() - minOf(rows.map(x => x.t0 || Date.now()));
    const left = PROGRESSO.left(ms), text = I18N.t("conv.row.ready", { done: rows.length - CONVROWS.running().length, n: rows.length, time: convElapsed(ms) });
    return " · " + text + (left ? " · " + I18N.t("conv.row.left", { time: convElapsed(left) }) : "");
  }
  const onceBatch = () => { let v = /** @type {string | null} */ (null); return () => v ??= batchOf(); };
  // Keep the batch clock available on hover without ticking in the visible list.
  function detail(/** @type {ConvRow} */ r, batch = batchOf) {
    const label = CONVROWS.label(r);
    if (!r.t0 || r.state === "fail" || r.state === "done" || r.state === "choose" || typeof PROGRESSO === "undefined") return label;
    const preview = r.state === "index" && r.pc != null && typeof window !== "undefined" && /** @type {any} */ (window).TICPROV?.detail?.(r.name, r.pc);
    return (preview || label) + batch();
  }
  function one(/** @type {ConvRow} */ r, batch = batchOf) {
    const fail = r.state === "fail", lab = EH(r.name), x = T(fail ? "files.up.close" : "files.up.cancel", { name: r.name });
    const retry = fail ? `<button type="button" class="sec sm" style="min-height:24px" data-up-retry aria-label="${EH(T("files.up.retryName", { name: r.name }))}">${EH(T("files.up.retry"))}</button>` : "";
    return `<div class="fl pend up${fail ? " err" : ""}" data-up="${lab}" title="${EH(CONVROWS.label(r))}"${fail ? "" : ' aria-busy="true"'}><i></i><div class="fi"${fail ? ' style="flex-wrap:wrap"' : ""}><b title="${EH(detail(r, batch))}">${EH(r.name.replace(RUN_END, "$1"))}</b><small${fail ? ' style="white-space:normal;overflow-wrap:anywhere;flex-basis:100%"' : ""} data-uptxt>${EH(txt(r))}</small>${retry}` +
      (fail ? (r.diag && typeof DIAG !== "undefined" ? DIAG.html(r.diag, EH, T) : "") : `<div class="prog" role="progressbar" aria-valuemin="0" aria-valuemax="100" ${r.state === "done" || r.pc != null || r.bar != null ? `aria-valuenow="${pcOf(r)}"` : ""} aria-label="${EH(r.name + ": " + CONVROWS.label(r))}"><i style="width:${pcOf(r)}%"></i></div>`) +
      `</div><button type="button" data-up-x="${lab}" aria-label="${EH(x)}" title="${EH(x)}">&times;</button></div>`;
  }
  const head = () => CONVROWS.running().length && CONVROWS.onCancel ? `<div class="fl-uphead sm muted"><span class="cp-num" data-cvhead>${EH(CONVROWS.ready())}</span><button type="button" class="sec sm" data-up-all title="${EH(T("load.cancel.title", {}))}">${EH(T("conv.cancel", {}))}</button></div>` : "";
  // the shape of the box: the count line or not, the rows in order and which ones failed. The box is written again only when its shape changes (`box._k`); else every row
  // and the count are brought up to date in place, as a new percent does (fill): 200 rows written again cost ~10 ms per repaint, many times a second while files arrive
  const shape = (/** @type {string} */ hd, /** @type {ConvRow[]} */ rs) => (hd ? "h" : "") + rs.map(r => "\n" + (r.state === "fail" ? "!" : "") + r.name).join("");
  let fresh = /** @type {string | null} */ (null);
  /** the rows, for renderFileList */
  const html = () => { const now = known(), batch = onceBatch(); inList = now.open; const hd = head(), rs = rows(now); fresh = shape(hd, rs); return `<div id="fl-up">${hd}${rs.map(r => one(r, batch)).join("")}</div>`; };
  // × takes the row out at once; `skip` keeps a loading file out of the list at any stage
  async function cancel(/** @type {string} */ name) {
    const r = CONVROWS.find(name); if (!r) return;
    if (r.state === "fail") return CONVROWS.drop(name);
    CONVROWS.skip.add(name); CONVROWS.drop(name);
    // read, and about to be opened: removed like an open file, with its Undo
    const f = r.state === "done" && ST.files.find((/** @type {FileRiga} */ x) => x.name === name);
    if (f) return removeSourceRow(f);
    // not started yet (the engine is still starting): the file leaves the queue of the drop
    if (r.state === "engine") return;
    OPENNOW.hold([name]); FILETAB.soon();
    if (ConvUI.stop(name)) return;
    try { await window.MZLAB_RUST?.rpc?.({ op: "lr_cancel", names: [name] }); } catch (_) { /* read already: upload0 takes it out */ }
  }
  function wire(/** @type {HTMLElement} */ box) {
    const all = /** @type {HTMLElement | null} */ (box.querySelector("[data-up-all]")); if (all) all.onclick = () => { if (CONVROWS.onCancel) CONVROWS.onCancel(); };
    box.querySelectorAll("[data-up-x]").forEach(b => { /** @type {HTMLElement} */ (b).onclick = () => cancel(/** @type {HTMLElement} */ (b).dataset.upX || ""); });
    // Use the ordinary picker in the user gesture. Cancelling leaves the error and diagnostics intact.
    box.querySelectorAll("[data-up-retry]").forEach(b => { /** @type {HTMLElement} */ (b).onclick = () => pickFiles(); });
    const v = window.MZLAB_VERSION;
    box.querySelectorAll(".fl.up.err").forEach(el => { const r = CONVROWS.find(/** @type {HTMLElement} */ (el).dataset.up || ""), d = el.querySelector(".diag"); if (r && r.diag && d) DIAG.cabla(d, r.diag, v, T); });
  }
  /** after a repaint of the loading table: the rows again, without rebuilding the list */
  function paint() {
    let box = document.getElementById("fl-up");
    // before the first list is drawn (no session yet) the rows get their box at the end of the side list
    if (!box) { const fl = document.getElementById("flst"); if (!fl || !CONVROWS.rows.length) return; box = document.createElement("div"); box.id = "fl-up"; fl.appendChild(box); }
    const b = /** @type {any} */ (box), hd = head(), rs = rows(), k = shape(hd, rs), batch = onceBatch();
    if (b._k === undefined && fresh != null) b._k = fresh;
    fresh = null;
    if (b._k !== k) {
      // Keep the same file on redraw. When it leaves, follow its neighbour, never the batch cancel button.
      const active = document.activeElement;
      const index = active?.hasAttribute("data-up-x") ? Array.from(box.querySelectorAll("[data-up-x]")).indexOf(active) : -1;
      box.innerHTML = hd + rs.map(r => one(r, batch)).join(""); b._k = k; wire(box);
      if (index >= 0 && document.activeElement === document.body) {
        const buttons = /** @type {NodeListOf<HTMLButtonElement>} */ (box.querySelectorAll("button[data-up-x]"));
        const same = rs.findIndex(r => r.name === active?.getAttribute("data-up-x"));
        (buttons[same < 0 ? Math.min(index, buttons.length - 1) : same] || document.getElementById("addf"))?.focus();
      }
    }
    else {
      const at = new Map([...box.children].map(e => [/** @type {HTMLElement} */ (e).dataset.up, e]));
      rs.forEach(r => { const el = at.get(r.name); if (el) fillRow(el, r, batch); });
      const c = box.querySelector("[data-cvhead]"), t = hd && CONVROWS.ready(); if (c && c.textContent !== t) c.textContent = t;
    }
    const fl = document.getElementById("flst"); if (fl) fl.setAttribute("aria-busy", String(!!box.querySelector("[aria-busy=true]")));
  }
  /** a new percent: only its bar and its text */
  function fill(/** @type {ConvRow} */ r) {
    // A failure or a cancel can arrive via fill: write the rows again.
    if (/^(fail|cancel)$/.test(r.state)) return paint();
    const el = document.querySelector(`#fl-up [data-up="${CSS.escape(r.name)}"]`); if (!el) { paint(); return; }
    fillRow(el, r);
  }
  // what one() writes that moves while the file loads: the short text, the title, the bar and its label
  function fillRow(/** @type {Element} */ el, /** @type {ConvRow} */ r, batch = batchOf) {
    const t = el.querySelector("[data-uptxt]"), s = txt(r), l = CONVROWS.label(r), pc = String(pcOf(r)); if (t && t.textContent !== s) t.textContent = s;
    if (/** @type {HTMLElement} */ (el).title !== l) /** @type {HTMLElement} */ (el).title = l;
    const name = el.querySelector("b"); if (name) name.title = detail(r, batch);
    const b = el.querySelector(".prog"), i = b && /** @type {HTMLElement | null} */ (b.querySelector("i")), al = r.name + ": " + l;
    if (b && i && r.state !== "done" && r.pc == null && r.bar == null) { b.removeAttribute("aria-valuenow"); i.style.width = pc + "%"; }
    else if (b && i && b.getAttribute("aria-valuenow") !== pc) { b.setAttribute("aria-valuenow", pc); i.style.width = pc + "%"; }
    if (b && b.getAttribute("aria-label") !== al) b.setAttribute("aria-label", al);
  }
  // CONVROWS updates the cells of the loading table in place and repaints it on a new row: the side rows follow the same calls
  const f0 = CONVROWS.fill.bind(CONVROWS), p0 = CONVROWS.paint.bind(CONVROWS);
  CONVROWS.fill = (/** @type {ConvRow} */ r) => { f0(r); if (!CONVROWS.pq) fill(r); };
  // Share the table's pending repaint. Rebuilding the side list on every add blocks Cancel on large batches.
  CONVROWS.paint = () => {
    if (CONVROWS.pq) return;
    p0();
    queueMicrotask(paint);
  };
  return { html, paint, wire, any: () => rows().length > 0 };
})());

// the parts of the read report that were not read whole, one per line (the engine's own short text): "" without a report
function partsText(/** @type {string} */ file) {
  try {
    const r = JSON.parse(window.LETTORI_MOD.report.get(file) || "null");
    return r ? (r.parts || []).filter((/** @type {any} */ p) => p.state !== "read").map((/** @type {any} */ p) => "\n· " + p.detail).join("") : "";
  } catch (_) { return ""; }
}

// what a file read in part lacks, in the words of its row of the loading: "" for a whole one (also said in the study report, rapporto-corpo.js)
function partText(/** @type {string} */ file) {
  const lr = /** @type {any} */ (window).MZLAB_LR, n = lr?.missing?.get(file) || 0;
  if (!n && !lr?.broken?.(file)) return "";
  const row = lr.files.get(file) || {}, note = lr.noteKey(file), cause = lr.causes.get(file) || "", read = (row.n_spectra || row.scans || 0) - (note === "conv.row.noEvent" ? 0 : lr.short?.get(file) || 0), fix = (/** @type {number} */ x) => I18N.fix(x, 0);
  const p = { read: fix(read), declared: fix(read + n), n: fix(n) };
  // a cause without a row text of its own says what its warning says: only a cut file "ends before the rest"
  return note ? I18N.t(note, p) : cause && cause !== "warn.file.truncated" ? I18N.t("conv.row.part", p) + "\n" + I18N.t(cause) : I18N.t("conv.row.missing", p) + "\n" + I18N.t("warn.file.truncated");
}
