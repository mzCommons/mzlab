// @ts-strict
// «Send report» of the error box (errori.js loads this module on click). A dialog shows the exact text of the report (version, system, recent errors: bug-report-testo.js
// kind «crash», no file names, no data), an optional note of the user, and three actions: «Send» (the one POST of the settings report panel to the feedback Worker, no account), open a new
// public GitHub issue with that text (the user presses «Submit» there) or copy it. Nothing leaves the page before one of the first two is pressed.
import { campiDiagnostica, righe, rapporto, titolo, urlIssue, TIPI, FEEDBACK_URL, FEEDBACK_MAX } from "./bug-report-testo.js";
import { istantanea, nomi } from "./bug-report-dati.js";

/** @type {any} */
const W = window;
const t = (/** @type {string} */ k, /** @type {Record<string, string>} */ p = {}) => (W.I18N ? W.I18N.t(k, p) : k);
const ID = "errrep";
const CSS = `#${ID}{max-width:min(640px,calc(100vw - 24px));width:100%;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:16px}
#${ID} h2{margin:0 0 8px;font-size:1.125rem}#${ID} p,#${ID} label{font-size:.8125rem}#${ID} .er-priv{display:inline-block;color:var(--accent);font-size:.8125rem;margin:0 0 8px}#${ID} textarea{display:block;width:100%;box-sizing:border-box;font:12px/1.4 ui-monospace,Menlo,Consolas,monospace;color:var(--ink);background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:6px 8px;margin:4px 0 10px}
#${ID} .er-act{display:flex;flex-wrap:wrap;gap:8px;align-items:center}#${ID} .er-act>*{min-height:32px;display:inline-flex;align-items:center;padding:0 12px;border-radius:6px;border:1px solid var(--line);background:var(--panel);color:var(--ink);font:inherit;font-weight:600;cursor:pointer;text-decoration:none}
#${ID} .er-act .er-send{background:var(--accent);border-color:var(--accent);color:var(--bg)}#${ID} :is(button,a,textarea):focus-visible{outline:2px solid var(--accent);outline-offset:2px}`;

/** The report of the errors seen now: the snapshot goes through the same anonymising fields of the bug report. @param {string} what the user's note */
export async function testo(what = "") {
  const fields = campiDiagnostica(await istantanea(), nomi(), W.DIAG ? (/** @type {string} */ s) => W.DIAG.pulisci(s, 400) : undefined, TIPI.crash.keys);
  const body = rapporto({ what: what.trim() || t("errrep.none"), kind: "crash", diag: righe(fields) }, t);
  const u = urlIssue({ kind: "crash", title: titolo(what, t("errrep.empty"), TIPI.crash.prefix), body, ambiente: navigator.userAgent, cut: "\n\n" + t("errrep.cut") });
  const title = titolo(what, t("errrep.empty"), TIPI.crash.prefix);
  return { body, title, url: u.url, truncated: u.truncated };
}

/** Opens (or refreshes) the dialog. */
export async function apri() {
  if (!document.getElementById(ID + "-st")) { const st = document.createElement("style"); st.id = ID + "-st"; st.textContent = CSS; document.head.appendChild(st); }
  let d = /** @type {HTMLDialogElement | null} */ (document.getElementById(ID));
  if (!d) {
    d = document.createElement("dialog"); d.id = ID; d.setAttribute("aria-labelledby", ID + "-h");
    /** @param {string} tag @param {string} [cls] @param {Record<string, string>} [at] */
    const el = (tag, cls = "", at = {}) => { const e = document.createElement(tag); if (cls) e.className = cls; for (const k of Object.keys(at)) e.setAttribute(k, at[k]); return e; };
    const act = el("div", "er-act"), go = el("a", "er-open", { target: "_blank", rel: "noopener noreferrer", href: "#" });
    act.append(el("button", "er-send er-go", { type: "button" }), go, el("button", "er-copy", { type: "button" }), el("button", "er-close", { type: "button" }));
    d.append(el("h2", "", { id: ID + "-h" }), el("p", "er-intro"), el("a", "er-priv", { target: "_blank", rel: "noopener noreferrer", href: "https://github.com/mzCommons/mzlab/blob/main/docs/users/privacy.md" }), el("label", "er-nl", { for: ID + "-note" }), el("textarea", "", { id: ID + "-note", rows: "2" }),
      el("label", "er-tl", { for: ID + "-txt" }), el("textarea", "", { id: ID + "-txt", rows: "12", readonly: "" }), act, el("p", "er-st", { role: "status", "aria-live": "polite" }));
    document.body.appendChild(d);
    const q = (/** @type {string} */ s) => /** @type {any} */ (d).querySelector(s);
    /** @type {{body: string, title: string} | null} */ let last = null;
    const fill = async () => { const r = await testo(q("#" + ID + "-note").value); q("#" + ID + "-txt").value = r.body; q(".er-open").href = r.url; last = r; q(".er-st").textContent = r.truncated ? t("errrep.cutNote") : ""; };
    q("#" + ID + "-note").addEventListener("input", fill);
    q(".er-send").onclick = async () => {
      const st = q(".er-st"), b = q(".er-send"), r = last;
      if (!r) return;
      if (navigator.onLine === false) { st.textContent = t("bug.offline"); return; }
      b.disabled = true; st.textContent = t("bug.sending");
      try {
        const body = r.body.length > FEEDBACK_MAX ? r.body.slice(0, FEEDBACK_MAX - 80).replace(/[\uD800-\uDBFF]$/, "") + "\n\n" + t("errrep.cut") : r.body;
        const res = await fetch(FEEDBACK_URL, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ kind: TIPI.crash.label, title: r.title, body }) });
        if (!res.ok) throw new Error(String(res.status));
        st.textContent = t("bug.sent", { n: String((await res.json()).number) });
        return;                                     // sent once: the button stays off, so a second press cannot file the same report again
      } catch (_) { st.textContent = t("bug.sendFail"); }
      b.disabled = false;
    };
    q(".er-copy").onclick = async () => { try { await clipboardCopy({ "text/plain": q("#" + ID + "-txt").value }); q(".er-st").textContent = t("errrep.copied"); } catch (_) { q("#" + ID + "-txt").select(); } };
    q(".er-close").onclick = () => /** @type {HTMLDialogElement} */ (d).close();
    d.addEventListener("close", () => d && d.remove());
    q("h2").textContent = t("errrep.title"); q(".er-intro").textContent = t("errrep.intro"); q(".er-priv").textContent = t("bug.privacy"); q(".er-nl").textContent = t("errrep.note"); q(".er-tl").textContent = t("errrep.text");
    q(".er-open").textContent = t("errrep.open"); q(".er-open").title = t("errrep.open.tip"); q(".er-send").textContent = t("bug.send"); q(".er-send").title = t("bug.send.tip"); q(".er-copy").textContent = t("errrep.copy"); q(".er-copy").title = t("errrep.copy.tip"); q(".er-close").textContent = t("errrep.close");
    await fill();
  }
  if (!d.open) d.showModal();
}
