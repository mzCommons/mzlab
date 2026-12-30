// @ts-strict
// @ts-noany
"use strict";
// The panel of the reference lists (search, the lists and their table), fetched by LISTE.mount on first use: liste.js keeps the engine and the stored lists,
// and hands over what the panel needs of them.
/** @param {Record<string, any> & { ST: { lists: Bag[], userLists: Bag[], idx: any, err: any }, arrays: (idx: Bag, pol: number) => Bag[][], exclItems: () => { kind: string, key: string }[],
 *   addUserListFromCsv: (filename: string, text: string, name: string | undefined, partial: boolean) => Promise<{ list: Bag | null, errors: Bag[], valid: number }>, rowErr: (e: Bag) => string }} parts
 *   @returns {(container: HTMLElement, opt: Bag) => Bag | undefined} */
const LISTE_PANEL = parts => {
  const { KEY_LISTS, ST, TEMPLATE, activeMap, addUserListFromCsv, arrays, deleteUserList, ensure, exclItems, exclReset, exclSet, filterOf, isOn, lookup, rd, ready, renameUserList, rowErr, setOn, toggleListActive, wireLab, noRef, setShort } = parts;
  // ---------------------------------------------------------------- UI component: mount(container, opt) & open(opt)
  const EH = (/** @type {unknown} */ s) => String(s == null ? "" : s).replace(/[&<>"]/g, c => (/** @type {Record<string, string>} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }))[c]);
  const fmtSub = (/** @type {string} */ f) => EH(f).replace(/([A-Z][a-z]?|\))(\d+)/g, "$1<sub>$2</sub>").replace(/(\d?[+-])$/, "<sup>$1</sup>");

  // the markup of the panel: search bar, active lists, user lists, exclusions and the table (the handlers are bound in mount())
  // a list is named in its data, without the trailing reference: «Known contaminants (Keller et al.)»
  const grpName = (/** @type {Bag} */ L) => noRef(L.name_en || L.name || L.id);
  const srcName = (/** @type {string} */ id, /** @type {string} */ fallback) => { const L = [...ST.lists, ...ST.userLists].find(x => x.id === id); return L ? grpName(L) : noRef(fallback); };
  function panelHtml(/** @type {Bag} */ state) {
    const compact = state.mode === "da";                      // unit resolution: the short table
    return `
      <div class="liste-panel" style="display:flex;flex-direction:column;gap:6px;padding:6px 8px;height:100%;box-sizing:border-box;overflow:auto">
        <div id="lst-ref-box" style="display:flex;flex-direction:column;gap:6px;flex:1">
        <div class="liste-bar">
          <div class="lb-row">
            <label class="lb-grow"><span class="sr-only">${I18N.t("lst.qPh")}</span><input type="search" id="lst-q" value="${EH(state.q)}" placeholder="${I18N.t("lst.qPh")}" aria-label="${I18N.t("lst.qPh")}" autocomplete="off"></label>
          </div>
          <div id="lst-ctl"></div>
        </div>

        <div role="group" aria-labelledby="lst-src-lbl" style="display:flex;align-items:center;gap:6px;font-size:calc(12px*var(--tz,1));flex-wrap:wrap">
          <span class="muted" id="lst-src-lbl">${I18N.t("lst.active")}</span>
          <span id="lst-src-checks" class="lst-chips"></span>
        </div>

        <div style="display:${compact ? "none" : "flex"};align-items:center;font-size:calc(12px*var(--tz,1))">
          <label style="display:inline-flex;align-items:center;gap:5px;cursor:pointer" title="${I18N.t("lst.contSigns.title")}">
            <input type="checkbox" id="lst-cont-signs" ${isOn() ? "checked" : ""}>
            <span>${I18N.t("lst.contSigns")}</span>
          </label>
        </div>

        <div id="lst-add" style="display:flex;flex-wrap:wrap;align-items:center;gap:6px;font-size:calc(12px*var(--tz,1));padding:4px 8px;border:1px dashed var(--line,#cbd5e1);border-radius:6px">
          <button type="button" id="lst-add-btn">${I18N.t("lst.add.btn")}</button>
          <button type="button" id="lst-add-tpl">${I18N.t("lst.add.tpl")}</button>
          <button type="button" id="lst-check-btn">${I18N.t("ac.open")}</button>
          <button type="button" id="lst-review-btn">${I18N.t("tr.open")}</button>
          <input type="file" id="lst-review-file" accept=".csv,.tsv,.txt,text/csv,text/plain" hidden aria-label="${I18N.t("tr.open")}">
          <span class="muted">${I18N.t("lst.add.drop")}</span>
          <input type="file" id="lst-add-file" accept=".csv,.tsv,.txt,text/csv,text/plain" hidden aria-label="${I18N.t("lst.add.btn")}">
          <div id="lst-add-err" role="alert" style="flex:1 1 100%" hidden></div>
        </div>
        <details id="lst-lab" style="font-size:calc(12px*var(--tz,1))"><summary>${I18N.t("lst.lab.sum")}</summary><div id="lst-lab-box" style="padding:4px 0"></div></details>
        <details id="lst-about" style="font-size:calc(12px*var(--tz,1))"><summary>${I18N.t("lst.info.h")}</summary><div id="lst-lists"></div></details>
        <div id="lst-excl" class="sm" style="padding:4px 8px;border:1px dashed var(--line,#cbd5e1);border-radius:6px" hidden></div>
        <span id="lst-count" class="sm muted" role="status" aria-live="polite"></span>

        <div id="lst-table-wrap" role="region" tabindex="0" aria-label="${I18N.t("lst.tableName")}" style="flex:1;min-height:220px;overflow:auto;border:1px solid var(--line,#e2e8f0);border-radius:6px;background:var(--panel,#fff)">
          <table class="lct" style="width:100%;border-collapse:collapse;font-size:calc(12px*var(--tz,1))">
            <caption class="sr-only">${I18N.t("lst.title")}</caption>
            <thead>
              <tr style="position:sticky;top:0;background:var(--soft,#f1f5f9);z-index:2">
                <th scope="col" class="num" style="width:${compact ? 76 : 84}px" title="${I18N.t("lst.th.theo")}"><i>m/z</i></th>
                ${compact ? "" : `<th scope="col" class="num" style="width:70px">${I18N.t("lst.th.err")}</th>`}
                <th scope="col">${I18N.t("lst.col.name")}</th>
                ${compact ? "" : `<th scope="col">${I18N.t("lst.th.series")}</th>`}
                <th scope="col">${I18N.t("lst.th.ion")}</th>
                ${compact ? "" : `<th scope="col">${I18N.t("lst.col.formula")}</th>`}
                <th scope="col">${I18N.t("lst.th.pol")}</th>
                ${compact ? "" : `<th scope="col">${I18N.t("lst.th.class")}</th><th scope="col" class="lst-src-col">${I18N.t("lst.th.source")}</th>`}
              </tr>
            </thead>
            <tbody id="lst-tbody"></tbody>
          </table>
        </div>
        </div>
      </div>
  `;
  }

  // a CSV from the file picker or a drop: read in Rust; rows with errors are listed with their line, never skipped silently
  async function addFile(/** @type {File} */ f, /** @type {HTMLElement} */ elAddErr, /** @type {() => void} */ redraw) {
    elAddErr.hidden = true;
    let text;
    try { text = await FILESICURI.readText(f); } catch (x_) { const x = /** @type {Lanciato} */ (x_); elAddErr.hidden = false; elAddErr.textContent = I18N.t(x.key || "workflow.err.invalidFormat", x.params); return; }
    let r;
    try { r = await addUserListFromCsv(f.name, text, undefined, false); } catch (x_) { const x = /** @type {Lanciato} */ (x_); elAddErr.hidden = false; elAddErr.textContent = I18N.t(x.key || "err.reflist.request"); return; }
    if (r.list) { redraw(); return; }
    elAddErr.hidden = false;
    const shown = r.errors.slice(0, 20).map(rowErr), more = r.errors.length - shown.length;
    elAddErr.innerHTML = `<div><b>${r.errors.length ? I18N.t("lst.add.errs", { n: r.errors.length }) : I18N.t("lst.add.none")}</b></div><ul class="lst-add-errs" style="margin:2px 0 4px 16px;padding:0">${shown.map(t => `<li>${EH(t)}</li>`).join("")}</ul>${more > 0 ? `<div class="muted">${I18N.t("lst.more", { n: more })}</div>` : ""}`
      + (r.valid ? `<button type="button" id="lst-add-valid">${I18N.t("lst.add.importValid", { n: r.valid })}</button> ` : "") + `<button type="button" id="lst-add-cancel">${I18N.t("lst.add.cancel")}</button>`;
    const bv = elAddErr.querySelector("#lst-add-valid");
    if (bv) /** @type {HTMLElement} */ (bv).onclick = async () => { await addUserListFromCsv(f.name, text, undefined, true); elAddErr.hidden = true; redraw(); };
    /** @type {HTMLElement} */ (elAddErr.querySelector("#lst-add-cancel")).onclick = () => { elAddErr.hidden = true; };
  }

  // one row of the results table (compact: the short unit-resolution table)
  const listRowHtml = (/** @type {Bag} */ it, /** @type {boolean} */ compact, /** @type {boolean} */ hasMz, /** @type {boolean} */ byDa) => {
    const delta = hasMz ? (byDa ? (it.diffDa != null ? (it.diffDa >= 0 ? "+" : "") + it.diffDa.toFixed(3) + " Da" : "")
                                : (it.err != null ? (it.err >= 0 ? "+" : "") + it.err.toFixed(1) + " ppm" : "")) : "";
    const polBadge = it.pol === 1 ? `<span class="pol pos" title="${I18N.t("lst.pol.pos")}" style="font-size:calc(12px*var(--tz,1))">+</span>` : it.pol === -1 ? `<span class="pol neg" title="${I18N.t("lst.pol.neg")}" style="font-size:calc(12px*var(--tz,1))">&minus;</span>` : `<span class="pol both" title="${I18N.t("lst.pol.both")}" style="font-size:calc(12px*var(--tz,1))">&plusmn;</span>`;
    const seriesInfo = it.series ? `<span class="sm" title="${I18N.t("lst.member", { n: it.series.n })}">${I18N.t(it.series.n === 1 ? "lst.unitShort.one" : "lst.unitShort.many", { n: it.series.n })}</span>` : "";
    if (compact) return `<tr>
      <td class="num font-mono"><b>${it.mz.toFixed(4)}</b></td>
      <td class="lst-name" title="${EH(it.name)}"><b>${EH(it.name)}</b></td>
      <td>${EH(it.adduct || I18N.t("lst.mzOnly"))}</td>
      <td>${polBadge}</td>
    </tr>`;
    return `<tr>
      <td class="num font-mono"><b>${it.mz.toFixed(4)}</b></td>
      <td class="num sm muted">${delta}</td>
      <td class="lst-name" title="${EH(it.name)}"><b>${EH(it.name)}</b></td>
      <td>${seriesInfo}</td>
      <td>${EH(it.adduct || I18N.t("lst.mzOnly"))}</td>
      <td>${it.formula ? fmtSub(it.formula) : "<span class='muted'>&ndash;</span>"}</td>
      <td>${polBadge}</td>
      <td class="sm muted">${EH(it.cls || "")}</td>
      <td class="sm lst-src-col">${EH(srcName(it.list, it.listName || it.list))}</td>
    </tr>`;
  };

  function wireChecks(/** @type {HTMLElement} */ container, /** @type {HTMLElement} */ elAddErr) {
    /** @type {HTMLElement} */ (container.querySelector("#lst-check-btn")).onclick = async () => {
      try { (await import("./target-review.js")).openAssignmentCheck(); }
      catch { elAddErr.hidden = false; elAddErr.textContent = I18N.t("ac.failed"); }
    };
    // a target list to go through from the keyboard (target-review.js); the CSV is read in Rust like every list, and nothing is added to the lists
    const elRev = /** @type {HTMLInputElement} */ (container.querySelector("#lst-review-file"));
    /** @type {HTMLElement} */ (container.querySelector("#lst-review-btn")).onclick = () => elRev.click();
    elRev.onchange = async () => {
      const f = elRev.files && elRev.files[0]; elRev.value = ""; if (!f) return;
      elAddErr.hidden = true;
      try { const m = await import("./target-review.js"); await m.openTargetReview({ text: await FILESICURI.readText(f), name: f.name }); } catch (x_) { const x = /** @type {Lanciato} */ (x_); elAddErr.hidden = false; elAddErr.textContent = I18N.t(x.key || "workflow.err.invalidFormat", x.params); }
    };
  }

  function mount(/** @type {HTMLElement} */ container, /** @type {Bag} */ opt = {}) {
    if (!container) return;
    ensure();

    // Initial state of controls
    const /** @type {Bag} */ state = {
      q: opt.mz != null ? String(opt.mz) : "",
      mode: opt.hr ? "ppm" : (opt.mz != null ? "da" : (window.TBL_HR ? (TBL_HR() ? "ppm" : "da") : "ppm"))     // only the layout: the short table at unit resolution
    };

    setShort(state.mode === "da");
    container.innerHTML = panelHtml(state);

    const find = (/** @type {string} */ id) => container.querySelector("#lst-" + id);
    const elQ = find("q");
    // the tolerance (number + Da/ppm) is the one of the Adducts & losses panel: same component, same remembered choice (calc-qui-ui.js, controls only)
    const elCtl = /** @type {HTMLElement | null} */ (find("ctl"));
    const tolView = elCtl && typeof CALCQUI !== "undefined" && CALCQUI.mount ? CALCQUI.mount({ ctl: elCtl, out: document.createElement("div"), idp: "lst-", controls: true, noPol: true, arg: () => ({ text: state.q, ans: 0 }), change: () => render() }) : null;
    const elTbody = find("tbody");
    const elWrap = /** @type {HTMLElement} */ (find("table-wrap"));
    /** @type {IntersectionObserver | null} */ let moreObs = null;
    const CHUNK = 100;
    const elCount = find("count");
    const elChecks = find("src-checks");
    const elChecksLbl = find("src-lbl");
    const elLists = find("lists");
    const elAbout = /** @type {HTMLElement} */ (find("about"));
    const elAddErr = /** @type {HTMLElement} */ (find("add-err"));
    const elContSigns = find("cont-signs");
    if (elContSigns) elContSigns.onchange = (/** @type {Event} */ e) => { setOn(/** @type {HTMLInputElement} */ (e.target).checked); };

    const /** @type {Record<string, () => string>} */ KIND_LBL = { entry: () => I18N.t("cont.excl.k.entry"), cls: () => I18N.t("cont.excl.k.cls"), list: () => I18N.t("cont.excl.k.list") };
    const elExcl = find("excl");
    function renderExcl() {
      const ex = exclItems();
      elExcl.hidden = !ex.length;
      if (!ex.length) return;
      elExcl.innerHTML = `<b>${I18N.t("cont.excl.h")}</b> ` + ex.map((q, i) => `<span style="display:inline-flex;align-items:center;gap:4px;background:var(--soft,#f1f5f9);padding:2px 6px;border-radius:4px;margin:2px 6px 2px 0">${KIND_LBL[q.kind]()}: <b>${EH(q.key)}</b> <button type="button" data-ex="${i}" aria-label="${EH(I18N.t("cont.excl.back"))}: ${EH(q.key)}" title="${EH(I18N.t("cont.excl.back"))}" style="border:none;background:none;cursor:pointer;color:var(--muted);padding:0 2px">&times;</button></span>`).join("") + ` <button type="button" id="lst-excl-reset">${I18N.t("cont.excl.reset")}</button>`;
      elExcl.querySelectorAll("[data-ex]").forEach((/** @type {HTMLElement} */ b) => { b.onclick = () => { const q = ex[Number(b.dataset.ex)]; exclSet(q.kind, q.key, false); renderExcl(); }; });
      elExcl.querySelector("#lst-excl-reset").onclick = () => { exclReset(); renderExcl(); };
    }
    function renderSourceChecks() {
      renderExcl();
      const act = rd(KEY_LISTS, {});
      const allLists = [...ST.lists, ...ST.userLists];
      const lbl = (/** @type {Bag} */ L) => `<span>${EH(grpName(L))}</span> <span class="muted">(${(L.items || []).length})</span>`;
      if (allLists.length < 2) {                              // one list only: a fixed chip, no switch
        const L = allLists[0];
        const one = L ? `<span class="lst-chip">${lbl(L)}</span>` : "";
        elChecks.innerHTML = one;
        elChecksLbl.hidden = true;
      } else {
        elChecksLbl.hidden = false;
        const chips = allLists.map(L => `<label class="lst-chip"><input type="checkbox" data-lid="${EH(L.id)}" ${act[L.id] !== false ? "checked" : ""}> ${lbl(L)}</label>`).join("");
        elChecks.innerHTML = chips;
        elChecks.querySelectorAll("input[data-lid]").forEach((/** @type {HTMLInputElement} */ chk) => {
          chk.onchange = () => { toggleListActive(/** @type {string} */ (chk.dataset.lid), chk.checked); render(); };
        });
      }

      renderLists();
    }

    // what each list is: name (with its link), how many, which version or date, where it comes from; the user's lists can be renamed and removed
    function renderLists() {
      const link = (/** @type {Bag} */ L) => { const i = L.info || {}; const n = EH(L.builtin ? L.name_en || L.name : L.name); return i.url ? `<a href="${EH(i.url)}" target="_blank" rel="noopener noreferrer">${n}</a>` : n; };
      // the short LR table carries no references: there only the user's own lists (rename, remove) are listed
      const shown = state.mode === "da" ? ST.userLists : [...ST.lists, ...ST.userLists];
      elAbout.hidden = !shown.length;
      elLists.innerHTML = shown.map(L => {
        const i = L.info || {}, mine = !L.builtin;
        const when = i.version || i.date ? [i.version, i.date].filter(Boolean).map(EH).join(" · ") : I18N.t("lst.info.noDate");
        const src = mine ? I18N.t("lst.info.local") + (L.filename ? " · " + I18N.t("lst.info.file", { file: EH(L.filename) }) : "")
          : i.source_known === false ? `<b>${I18N.t("lst.info.unknown")}</b>. ${EH(i.provenance || "")}` : I18N.t("lst.info.source", { source: EH(L.source || "") }) + (i.doi ? ` · DOI <a href="https://doi.org/${EH(i.doi)}" target="_blank" rel="noopener noreferrer">${EH(i.doi)}</a>` : "");
        const cov = I18N.t("lst.info.count", { n: (L.items || []).length, m: i.compounds || 0 }) + (i.classes ? " · " + I18N.t("lst.info.classes", { n: i.classes }) : "");
        return `<div class="lst-info" data-lid="${EH(L.id)}" style="padding:4px 0;border-top:1px solid var(--line,#e2e8f0)">
          <div><b class="lst-info-name">${link(L)}</b>${mine ? ` <button type="button" data-ren="${EH(L.id)}" class="sm">${I18N.t("lst.info.rename")}</button> <button type="button" data-del-ul="${EH(L.id)}" title="${I18N.t("lst.userDelete")}" class="sm">${I18N.t("lst.info.remove")}</button>` : ""}</div>
          <div class="muted">${cov}</div><div class="muted">${when}</div><div class="muted lst-info-src">${src}</div></div>`;
      }).join("");
      elLists.querySelectorAll("[data-del-ul]").forEach((/** @type {HTMLElement} */ b) => {
        b.onclick = async () => { await deleteUserList(/** @type {string} */ (b.dataset.delUl)); renderSourceChecks(); render(); };
      });
      elLists.querySelectorAll("[data-ren]").forEach((/** @type {HTMLElement} */ b) => {
        b.onclick = () => {
          const L = ST.userLists.find(x => x.id === b.dataset.ren); if (!L) return;
          const row = /** @type {HTMLElement} */ (b.closest(".lst-info")), nm = /** @type {HTMLElement} */ (row.querySelector(".lst-info-name"));
          nm.innerHTML = `<input type="text" class="lst-ren" value="${EH(L.name)}" aria-label="${I18N.t("lst.info.rename")}" style="width:60%">`;
          const inp = /** @type {HTMLInputElement} */ (nm.querySelector("input")); inp.focus(); inp.select();
          const done = async (/** @type {boolean} */ save) => { if (save) await renameUserList(L.id, inp.value); renderSourceChecks(); render(); };
          inp.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter") done(true); else if (e.key === "Escape") done(false); };
          inp.onblur = () => done(true);
        };
      });
    }

    const redrawAll_ = () => { renderSourceChecks(); render(); };
    const elAdd = /** @type {HTMLElement} */ (find("add")), elFile = /** @type {HTMLInputElement} */ (find("add-file"));
    /** @type {HTMLElement} */ (find("add-btn")).onclick = () => elFile.click(); wireLab(container, !!opt.lab);
    wireChecks(container, elAddErr);
    elFile.onchange = () => { const f = elFile.files && elFile.files[0]; elFile.value = ""; if (f) addFile(f, elAddErr, redrawAll_); };
    /** @type {HTMLElement} */ (find("add-tpl")).onclick = () => { if (typeof dl === "function") dl("known_mz_template.csv", TEMPLATE, "text/csv", { table: "reference-list-template" }); };
    elAdd.ondragover = (/** @type {DragEvent} */ e) => { e.preventDefault(); elAdd.style.background = "var(--soft,#f1f5f9)"; };
    elAdd.ondragleave = () => { elAdd.style.background = ""; };
    elAdd.ondrop = (/** @type {DragEvent} */ e) => { e.preventDefault(); elAdd.style.background = ""; const f = e.dataTransfer && e.dataTransfer.files[0]; if (f) addFile(f, elAddErr, redrawAll_); };

    let renderSeq = 0;
    async function render() {
      const mine = ++renderSeq;
      container.classList.toggle("lst-onelist", ST.lists.length + ST.userLists.length < 2);
      const idx = ST.idx;
      if (!idx) {
        elCount.textContent = I18N.t("lst.loadingLists");
        return;
      }

      // one field: an m/z ranks by distance, anything else filters by name, formula, class or source
      const { mz: qMz, txt: qTxt, byDa, tol: tolVal } = await filterOf(state.q), hasMz = qMz > 0;
      if (mine !== renderSeq) return;         // a newer text was typed while Rust read this one
      const compact = state.mode === "da";

      /** @type {Bag[]} */ let items = [];
      if (hasMz) {
        try { items = await lookup(idx, qMz, byDa, tolVal); } catch (e) { if (mine === renderSeq) { moreObs?.disconnect(); elTbody.innerHTML = ""; elWrap.scrollTop = 0; elCount.textContent = I18N.t("lst.lookupFailed", { why: String(/** @type {Error} */ (e).message || e) }); } return; }
        if (mine !== renderSeq) return;       // a newer render started while Rust answered
      } else {
        // Collect all items from active lists for browsing
        const act = activeMap();
        const pool = arrays(idx, 0);
        const seen = new Set();
        pool.forEach(arr => {
          arr.forEach((/** @type {Bag} */ it) => {
            const k = it.list + ":" + it.id + ":" + it.adduct + ":" + it.mz;
            if (!seen.has(k)) { seen.add(k); items.push(it); }
          });
        });
        items.sort((a, b) => a.mz - b.mz);
      }

      if (qTxt) {
        const rows = items.map(it => `${it.name || ""} ${it.formula || ""} ${it.cls || ""} ${it.source || ""}`);
        const keep = await (await loadScript("m:row-filter.js"), window.ROWFILTER).filterRows(qTxt, rows, { mz: items.map(it => it.mz) });
        if (mine !== renderSeq) return;
        if (keep) items = items.filter((_, i) => keep.has(i));
      }

      moreObs?.disconnect(); elTbody.innerHTML = ""; elWrap.scrollTop = 0;     // before the empty return: no stale observer or rows
      if (!items.length) {
        if (elCount) elCount.textContent = I18N.t("lst.count", { n: 0 });
        elTbody.innerHTML = `<tr><td colspan="${compact ? 4 : 9}" class="muted">${/** @type {any} */ (window).EMPTYLEAF("empty.lists")}</td></tr>`;
        return;
      }

      // infinite scroll: a chunk of rows at a time, the next one when the end of the table comes into view; the count follows what is on screen
      // The dialog clips the bottom of its scrolling table when controls wrap. Elsewhere the table can grow with its rows, so keep the viewport root.
      let n = 0;
      const more = () => {
        const next = items.slice(n, n + CHUNK);
        n += next.length;
        elTbody.querySelector("#lst-more")?.remove();
        const rows = next.map((/** @type {Bag} */ it) => listRowHtml(it, compact, hasMz, byDa)).join(""), cut = n < items.length;
        const tail = cut ? `<tr id="lst-more" aria-hidden="true"><td colspan="${compact ? 4 : 9}" class="sm muted">&hellip;</td></tr>` : "";
        elTbody.insertAdjacentHTML("beforeend", rows + tail);
        if (elCount) elCount.textContent = cut ? I18N.t("lst.count.cut", { n, m: items.length }) : I18N.t("lst.count", { n: items.length });
        const sentinel = elTbody.querySelector("#lst-more");
        if (sentinel) { moreObs?.disconnect(); moreObs = new IntersectionObserver(es => { if (es.some(e => e.isIntersecting)) more(); }, { root: elWrap.closest("#refdlg, #libdlg") ? elWrap : null }); moreObs.observe(sentinel); }
      };
      more();
    }

    // Bind event listeners
    elQ.oninput = (/** @type {Event} */ e) => { state.q = /** @type {HTMLInputElement} */ (e.target).value; if (tolView) CALCQUI.sync(tolView); render(); };

    const drawn = ready().then(() => {
      renderSourceChecks();
      return render();
    });

    return { render, state, drawn };               // `drawn`: the table is in place (the drawer holds the panel unpainted until then)
  }
  return mount;
};
