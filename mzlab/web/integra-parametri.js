// @ts-nocheck
// The dialog of the automatic-integration settings (applies to every panel): blocks side by side, one row per setting (label, field, one-line hint); the
// shape gates of «every peak» (ShapeGates: 0 = off, integra-tutti.js sends them only when one is on) behind their own button so the dialog fits a 720 px
// screen, open at once when one is on. The values live in PK of picchi.js (one undoable command, stored). Loaded by picchi.js (peakParams) on first use.
const GATES = ["lrMinHalf", "lrMaxFwhm", "lrMaxAsym"];

export function open() {
  const on = GATES.some(k => PK[k] > 0);      // shown at once when one is on, so a choice in force is never out of sight
  const B = /** @type {Record<string, string>} */ ({ edgeFrac: "0:100", win: ">0", tail: ">0", snMin: "0:", multi: "0:100", hrSmooth: "3:99 i", hrSn: "0:", minPts: "0:99 i", minSn: "0:", lrSmooth: "0:99 i", lrValley: "0:100", lrSn: "0:", lrMinHalf: "0:99 i", lrMaxFwhm: "0:", lrMaxAsym: "0:" });
  const f = (/** @type {string} */ k) => `<label class="pk-row"><span>${I18N.t(`pk.${k}`)}</span><input data-pk="${k}" data-num="${B[k]}" value="${PK[k]}" inputmode="decimal"><span class="muted sm">${I18N.t(`pk.${k}.h`)}</span></label>`;
  const sec = (/** @type {string} */ k, /** @type {string[]} */ keys, at = "") => `<fieldset class="pk-sec pk-rows"${at}><legend>${I18N.t(`pk.sec.${k}`)}</legend>${keys.map(f).join("")}</fieldset>`;
  big(I18N.t("pk.title"), `<div class="pk-grid">${sec("lr", ["edgeFrac", "win", "tail", "snMin", "multi"])}<div class="pk-stack">${sec("hr", ["hrSmooth", "hrSn"])}${sec("guard", ["minPts", "minSn"])}</div>${sec("lrall", ["lrSmooth", "lrValley", "lrSn"]).replace("</fieldset>", `<label class="pk-row"><span>${I18N.t("pk.lrSplit")}</span><select data-pk="lrSplit">${[0, 1].map(v => `<option value="${v}"${PK.lrSplit === v ? " selected" : ""}>${I18N.t(`pk.split.${v}`)}</option>`).join("")}</select><span class="muted sm">${I18N.t("pk.lrSplit.h")}</span></label></fieldset>`)}${sec("gates", GATES, ` id="pk-gates"${on ? "" : " hidden"}`)}<fieldset class="pk-sec pk-rows"><legend>${I18N.t("pk.sec.base")}</legend><label class="pk-row"><span>${I18N.t("pk.base")}</span><select data-pk="bmode">${BMODES.map((k, v) => `<option value="${v}"${PK.bmode === v ? " selected" : ""}>${I18N.t(`int.base.${k}`)}</option>`).join("")}</select><span class="muted sm">${I18N.t("pk.base.h")}</span></label></fieldset></div>
    <div id="pk-prevout" class="muted sm" role="status" aria-live="polite"></div>
    <div class="pk-act"><button id="pk-gates-btn" type="button" aria-controls="pk-gates" aria-expanded="${on}">${I18N.t("pk.gates")}</button> <button id="pk-prev" type="button">${I18N.t("pk.preview")}</button> <button id="pk-def" type="button">${I18N.t("pk.default")}</button> <button id="pk-ok" type="button" class="go">${I18N.t("pk.apply")}</button></div>`, () => {
    const gb = Q("#pk-gates-btn");
    gb.onclick = () => { const s = Q("#pk-gates"), open = s.hidden; s.hidden = !open; gb.setAttribute("aria-expanded", String(open)); };
    let prev = 0;      // the preview in force; a change of any field or a reset drops its answer
    const stale = () => { prev++; const o = Q("#pk-prevout"); if (o) o.textContent = ""; };
    document.querySelectorAll("#bigbody [data-pk]").forEach(i => i.addEventListener("input", stale));
    const rdv = () => document.querySelectorAll("#bigbody [data-pk]").forEach(i => { i.value = String(PK[i.dataset.pk]); });
    // what the engine would find on the active trace with the values typed: the same call as «Integrate every peak shown», nothing stored
    Q("#pk-prev").onclick = async () => {
      const out = Q("#pk-prevout"), p = E.active, a = p && p._a, s = a && a.sr && (p.intf && p.intf !== "all" ? a.sr.find(q => q.key === p.intf) : a.sr.find(q => !isHid(p, q)));
      if (!s || !window.QUALITA) { out.textContent = I18N.t("pk.preview.none"); return; }
      if (hrTrace(s)) { out.textContent = I18N.t("pk.preview.hr"); return; }
      const v = { ...PK }; document.querySelectorAll("#bigbody [data-pk]").forEach(i => { const n = numIt(i.value); if (n >= 0) v[i.dataset.pk] = n; });
      v.lrSmooth = v.lrSmooth ? Math.max(3, Math.round(v.lrSmooth) | 1) : 0;
      const { engineParams, engErr } = await import("./integra-tutti.js"), my = ++prev, txt = await QUALITA.lrAuto(s.x, s.y, a.x0, a.x1, engineParams(v));
      if (my !== prev) return;      // a setting changed meanwhile: this answer is for old values
      if (txt == null || txt[0] === "E") { out.textContent = txt ? engErr(txt) : I18N.t("int.autoOff"); return; }      // the engine's words for a refusal (a gate out of range), else the generic line
      const r = JSON.parse(txt);
      out.textContent = ((E.files[s.k] || {}).file ? (E.files[s.k].file + ": ") : "") + I18N.t("pk.preview.out", { n: r.peaks.length, rts: r.peaks.map(k => I18N.num(k.rt, 2)).join(", ") || "-", noise: I18N.sciE(r.params.noise) });
    };
    Q("#pk-def").onclick = () => { COMMANDS.run("peaks.settings", COMMANDS.GLOBAL, () => Object.assign(PK, PK_DEF)); pkSave(); rdv(); stale(); };
    Q("#pk-ok").onclick = () => {
      COMMANDS.run("peaks.settings", COMMANDS.GLOBAL, () => {
        document.querySelectorAll("#bigbody [data-pk]").forEach(i => { const v = numIt(i.value); if (v >= 0) PK[i.dataset.pk] = v; });
        PK.hrSmooth = Math.max(3, Math.round(PK.hrSmooth) | 1); PK.lrSmooth = PK.lrSmooth ? Math.max(3, Math.round(PK.lrSmooth) | 1) : 0;
      });
      pkSave(); Q("#bigdlg").close();
    };
  });
}

window.PKDLG = { open };
