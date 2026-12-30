// @ts-check
// TPMINE-PRIVATE  Ion mobility and CCS of the rows of the Feature table (window.PIPEMOB): the button «Mobility and CCS» asks the engine which ion to read in which file
// (`session.mobility`, op `ask`), reads the files open in Data (`api/mobility` with `ions`), and has the engine make the `row-mobility/1` of the answers (op `join`): the bytes of
// `mzlab-cli table mobility`. The document rides in the `mobility` key of the view spec, so the columns and the exports come from the engine. Nothing is computed here.
// «Split isomers» reads twice (`tops`, then the ops `parts` and `split`, `mzlab-cli table mobility --isomers`) and gives the new table to `o.reopen`: a row for each separate top.
(() => {
  "use strict";
  const G = /** @type {any} */ (window);
  /** ions of one request: the engine answers in a few seconds, so the line shows progress and Stop works */
  const PART = 300;
  /** why a row has no CCS, or a file gave nothing @type {Record<string, string>} */
  const WHY = { charge: "No charge in the table: type one in «z if unknown»", unit: "Drift time in ms: no CCS without a calibration", "err.cli.file": "not open in Data", "err.mobility.none": "no ion mobility" };
  const base = (/** @type {string} */ s) => String(s || "").replace(/\.gz$/i, "").replace(/\.(mzml|mzidx|raw|d)$/i, "").toLowerCase();
  const css = `#pipe #ft-mobs{flex-basis:100%}#pipe #ft-mobs:empty{display:none}#pipe .ft-mob{display:inline-flex;gap:6px;align-items:center}#pipe .ft-bar .ft-mob label{flex-direction:row;align-items:center;gap:4px}#pipe .ft-mob input{width:44px;min-height:28px;box-sizing:border-box}#pipe .ft-mob [hidden]{display:none}@media (pointer:coarse){#pipe .ft-mob input,#pipe .ft-mob button{min-height:44px}}`;

  const barHtml = () => `<span class="ft-mob" role="group" aria-label="Mobility and CCS"><button type="button" class="tpt-chip" id="ft-mobb" aria-describedby="ft-mobs">Mobility and CCS</button>
    <label data-tt="ft.mob.z">z if unknown<input id="ft-mobz" inputmode="numeric" autocomplete="off" placeholder="–"></label><button type="button" class="tpt-chip" id="ft-mobi" hidden aria-describedby="ft-mobs">Split isomers</button><button type="button" class="tpt-chip" id="ft-mobu" hidden>Undo split</button><button type="button" class="tpt-chip" id="ft-mobd" hidden>Save table</button><button type="button" class="tpt-chip" id="ft-mobx" hidden>Stop</button></span><div class="mut" id="ft-mobs" role="status"></div>`;
  /** the slot in Data of each file of the table, by name; only the files with ion mobility @param {string[]} names @returns {Map<number, number>} */
  function slots(names) {
    /** @type {Map<number, number>} */ const m = new Map(), files = typeof E === "undefined" ? [] : /** @type {any[]} */ (E.files);
    names.forEach((n, i) => { const f = files.find(x => x && !x.gone && x.ims && base(x.file) === base(n)); if (f) m.set(i, f.k); });
    return m;
  }

  /** o = { session, names, host (the element of the TPTAB), changed() (the view must be asked again), err(error) → text, reopen (optional: (bytes, doc) shows the table with the isomers apart),
   *  split (optional, for such a table: { doc, undo(), save() }) } */
  function mount(/** @type {HTMLElement} */ box, /** @type {any} */ o) {
    if (!document.getElementById("ft-mob-css")) { const c = document.createElement("style"); c.id = "ft-mob-css"; c.textContent = css; document.head.append(c); }
    const q = (/** @type {string} */ s) => /** @type {any} */ (box.querySelector(s)), b = q("#ft-mobb"), iso = q("#ft-mobi"), stop = q("#ft-mobx"), say = (/** @type {string} */ t) => { q("#ft-mobs").textContent = t; };
    /** @type {any} */ let doc = o.split ? o.split.doc : null;
    let run = 0;
    const why = () => (!o.session.mobility ? "This view cannot read the mobility" : !slots(o.names).size ? "Open in Data the files of this table that have ion mobility" : "");
    const sync = () => { const w = why(); b.setAttribute("aria-disabled", String(!!w)); b.style.opacity = w ? ".55" : ""; b.title = w || "Read the ion mobility of each row at its peak, in the file where it is tallest. With the charge it gives the CCS (1/K₀: N₂, 305 K; drift time: the calibration in the run)";
      iso.setAttribute("aria-disabled", String(!!w)); iso.style.opacity = b.style.opacity; iso.title = w || "One row for each isomer: a row whose ion has two or more separate tops in its mobilogram. Each new row has its part of the area in every file"; };
    /** the answers of one file, in parts @param {any} f @param {number | undefined} k @param {(n: number) => void} tick @param {() => boolean} live @param {Record<string, string>} more */
    async function read(f, k, tick, live, more) {
      if (k == null) return [{ file: f.file, error: "err.cli.file" }];
      const out = [];
      for (let i = 0; i < f.ions.length && live(); i += PART) {
        const ions = f.ions.slice(i, i + PART);
        const r = await fetch("api/mobility?" + new URLSearchParams({ k: String(k), ions: JSON.stringify(ions), ...more })), j = await r.json();
        // a part whose scans have no mobility says nothing of the others
        if (j.error && j.error_key !== "err.mobility.none") throw Object.assign(new Error(j.error), { key: j.error_key, params: j.params });
        out.push(j.error ? { file: f.file, error: j.error_key } : { file: f.file, answer: JSON.stringify(j) });
        tick(ions.length);
      }
      return out;
    }
    /** the columns of the document are shown */
    const columns = () => { for (const k of ["mobility", "ccs"]) { const c = o.host.querySelector(`[data-vc="${k}"]`); if (c && !c.checked) { c.checked = true; c.dispatchEvent(new Event("change", { bubbles: true })); } } };
    async function go(/** @type {boolean} */ split) {
      sync(); if (why()) { say(why()); return; }
      const text = q("#ft-mobz").value.trim(), z = text === "" ? 0 : Math.abs(+text);
      if (!Number.isInteger(z) || (text !== "" && z < 1)) { say("z needs a whole number"); q("#ft-mobz").focus(); return; }
      const mine = ++run, live = () => mine === run && box.isConnected, at = slots(o.names);
      const op = async (/** @type {any} */ r) => JSON.parse(await o.session.mobility(JSON.stringify({ z, ...r })));
      /** the answers of every file to what the engine asks @param {any[]} asked @param {Record<string, string>} more @param {string} what */
      const all = async (asked, more, what) => {
        const total = asked.reduce((n, f) => n + f.ions.length, 0), out = []; let n = 0;
        for (const f of asked) out.push(...await read(f, at.get(f.file), d => { n += d; if (live()) say(`${n.toLocaleString("en")} of ${total.toLocaleString("en")} ${what}`); }, live, more));
        return out;
      };
      b.disabled = iso.disabled = true; stop.hidden = false; say("Reading the mobility…");
      try {
        const answers = await all((await op({ op: "ask" })).files, split ? { tops: "1" } : {}, "rows");
        if (!live()) return;
        let got = null;
        if (split) {
          const parts = await all((await op({ op: "parts", answers })).files, { area: "1" }, "parts of isomers");
          if (!live()) return;
          const made = await op({ op: "split", answers, parts });
          if (!live()) return;
          if (made.table) { o.reopen(Uint8Array.from(atob(made.table), c => c.charCodeAt(0)), made.mobility); return; }
          got = made.mobility;
        } else got = await op({ op: "join", answers });
        if (!live()) return;
        doc = got; say(note(got)); columns(); o.changed();
      } catch (e) { if (live()) say(o.err(e)); }
      if (mine === run) { b.disabled = iso.disabled = false; stop.hidden = true; }
    }
    /** the rows that were split, and those left whole @param {any} d */
    const isomers = d => { if (!d.split) return ""; const n = Object.values(d.split), m = n.reduce((/** @type {number} */ s, /** @type {any} */ x) => s + x.length, 0);
      return (n.length ? `; ${n.length.toLocaleString("en")} split into ${m.toLocaleString("en")}` : "; no ion has two separate tops") + (d.whole.length ? `; ${d.whole.length.toLocaleString("en")} with isomers left whole: a file with their peak has no mobility here` : ""); };
    /** how many rows have a value, and what is missing with its reason @param {any} d */
    const note = d => {
      const rows = Object.values(d.rows), [no, time] = ["charge", "unit"].map(w => rows.filter((/** @type {any} */ r) => r.why === w).length);
      return `${rows.length.toLocaleString("en")} rows with a mobility` + (d.empty ? `, ${d.empty.toLocaleString("en")} without` : "") + (no ? `; ${no.toLocaleString("en")} have no charge, so no CCS` : "") + (time ? `; ${time.toLocaleString("en")} have a drift time without a CCS calibration` : "")
        + isomers(d) + Object.entries(d.missing).map(([k, w]) => `; ${d.files[+k]}: ${WHY[/** @type {string} */ (w)] || w}`).join("");
    };
    b.addEventListener("click", () => go(false)); iso.addEventListener("click", () => go(true));
    iso.hidden = !o.reopen || !!o.split;
    if (o.split) {
      const u = q("#ft-mobu"), d = q("#ft-mobd"); u.hidden = d.hidden = false;
      u.addEventListener("click", () => o.split.undo()); d.addEventListener("click", () => o.split.save());
      if (doc.z) q("#ft-mobz").value = String(doc.z);
      say(note(doc)); columns();
    }
    stop.addEventListener("click", () => { run++; b.disabled = iso.disabled = false; stop.hidden = true; say("Stopped"); b.focus(); });
    box.addEventListener("pointerover", sync); b.addEventListener("focus", sync); iso.addEventListener("focus", sync); sync();
    return { doc: () => doc, why: (/** @type {number} */ id) => { const r = doc && doc.rows[id]; return r && r.why ? WHY[r.why] || r.why : ""; } };
  }
  G.PIPEMOB = { mount, barHtml };
})();
