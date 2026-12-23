// @ts-strict
// The notice for a file of a version mzLab has never met (`novelty/1` of the engine): says so, and asks for one of three things: the details, the details with the header, the whole file.
// Everything that would leave the page is shown first; nothing is sent before «Send», and one version is asked about once (ASKED). Loaded only when such a file arrives.

/** @type {any} */
const W = window;
const t = (/** @type {string} */ k, /** @type {Record<string, string>} */ p = {}) => (W.I18N ? W.I18N.t(k, p) : k);
const ID = "newfile", ASKED = "mzlab.newfile.asked";
/** @typedef {{ maker: string, format: string, version: string, nearest: string, opened: boolean, size: string, headerSize: string, details: [string, string][], header: string }} Novelty */
const LEVELS = ["details", "header", "file"];
/** The private way of docs/users/send-files.md: a message without the file; the answer says how to send it, and the file stays in the private collection. */
const PRIVATE = "https://github.com/mzCommons/mzlab/discussions/new?category=offer-files";
const CSS = `#${ID}{width:min(520px,calc(100vw - 24px));box-sizing:border-box;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:20px;overscroll-behavior:contain}
#${ID} h2{margin:0 0 6px;font-size:1.125rem}#${ID} p{margin:0 0 10px;font-size:.875rem;line-height:1.45}#${ID} fieldset{border:0;padding:0;margin:14px 0 8px}#${ID} legend{padding:0;margin:0 0 4px;font-size:.875rem;font-weight:600}
#${ID} label{display:grid;grid-template-columns:auto 1fr auto;gap:0 10px;align-items:baseline;padding:8px 10px;margin:0 -10px;border-radius:6px;cursor:pointer;font-size:.875rem}#${ID} label:hover{background:color-mix(in srgb,var(--ink) 5%,transparent)}
#${ID} label:has(:checked){background:color-mix(in srgb,var(--accent) 10%,transparent)}#${ID} label input{margin:0;accent-color:var(--accent)}#${ID} label b{font-weight:600}
#${ID} label small{grid-column:2/4;font-size:.8125rem;color:var(--muted)}#${ID} label i{font-style:normal;font-size:.8125rem;color:var(--muted);font-variant-numeric:tabular-nums}
#${ID} .nf-priv{margin:0 0 8px;font-size:.8125rem;color:var(--muted)}#${ID}[data-level=details] .nf-priv{visibility:hidden}#${ID} .nf-priv a{color:var(--accent)}
#${ID} summary{cursor:pointer;font-size:.8125rem;padding:4px 0;width:fit-content}#${ID} pre{margin:4px 0 0;padding:8px 10px;max-height:168px;overflow:auto;background:var(--bg);border-radius:6px;font:12px/1.5 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap}
#${ID} .nf-act{display:flex;gap:8px;justify-content:flex-end;margin-top:16px}#${ID} .nf-act button{min-height:32px;padding:0 14px;border-radius:6px;border:1px solid var(--line);background:var(--panel);color:var(--ink);font:inherit;font-weight:600;cursor:pointer}
#${ID} .nf-act .nf-go{background:var(--accent);border-color:var(--accent);color:var(--bg)}#${ID} :is(button,input,summary,a,pre):focus-visible{outline:2px solid var(--accent);outline-offset:2px}
@media (pointer:coarse){#${ID} .nf-act button{min-height:44px}#${ID} label{padding-block:12px}}`;

/** The text of level `k`, exactly as it leaves the page. @param {Novelty} n @param {string} k */
export function preview(n, k) {
  const d = n.details.map(([a, b]) => `${a}: ${b}`).join("\n");
  return k === "details" ? d : k === "header" ? `${d}\n\n${n.header}` : `${d}\n\n${t("newfile.file.preview", { size: n.size })}`;
}
/** One question for each version of a format. @param {Novelty} n */
export const asked = n => { try { return JSON.parse(localStorage.getItem(ASKED) || "[]").includes(`${n.format} ${n.version}`); } catch (_) { return false; } };
/** @param {Novelty} n */
function remember(n) { try { const a = JSON.parse(localStorage.getItem(ASKED) || "[]"); localStorage.setItem(ASKED, JSON.stringify([...new Set([...a, `${n.format} ${n.version}`])])); } catch (_) { /* private mode: asked again next time */ } }

/** Opens the notice; `give(level)` does what the user chose. @param {Novelty} n @param {(level: string) => void} give */
export function open(n, give) {
  if (!document.getElementById(ID + "-st")) { const st = document.createElement("style"); st.id = ID + "-st"; st.textContent = CSS; document.head.append(st); }
  document.getElementById(ID)?.remove();
  const d = document.createElement("dialog"); d.id = ID; d.setAttribute("aria-labelledby", ID + "-h");
  /** @param {string} tag @param {string} [text] @param {string} [cls] */
  const el = (tag, text = "", cls = "") => { const e = document.createElement(tag); if (text) e.textContent = text; if (cls) e.className = cls; return e; };
  const h = el("h2", t("newfile.title")); h.id = ID + "-h";
  const p = { maker: n.maker, format: n.format, version: n.version, nearest: n.nearest };
  const set = el("fieldset"), box = el("details"), pre = el("pre"), act = el("div", "", "nf-act"), no = el("button", t("newfile.no")), go = el("button", "", "nf-go");
  set.append(el("legend", t("newfile.ask")));
  pre.tabIndex = 0;
  const pick = (/** @type {string} */ k) => { d.dataset.level = k; pre.textContent = preview(n, k); go.textContent = t(`newfile.${k}.go`); };
  for (const k of LEVELS) {
    const l = el("label"), i = document.createElement("input"); i.type = "radio"; i.name = ID; i.value = k; i.checked = k === "details"; i.onchange = () => pick(k);
    l.append(i, el("b", t(`newfile.${k}`)), el("i", k === "file" ? n.size : k === "header" ? n.headerSize : ""), el("small", t(`newfile.${k}.tip`)));
    set.append(l);
  }
  const priv = el("p", t("newfile.private") + " ", "nf-priv"), ask = document.createElement("a");
  ask.href = PRIVATE; ask.target = "_blank"; ask.rel = "noopener"; ask.textContent = t("newfile.private.go"); ask.title = t("newfile.private.tip"); priv.append(ask);
  box.append(el("summary", t("newfile.see")), pre);
  no.setAttribute("type", "button"); go.setAttribute("type", "button");
  no.onclick = () => d.close();
  go.onclick = () => { const k = d.dataset.level || "details"; d.close(); give(k); };
  d.addEventListener("close", () => { remember(n); d.remove(); });
  act.append(no, go);
  d.append(h, el("p", t("newfile.what", p)), el("p", t(n.opened ? "newfile.opened" : "newfile.closed", p)), set, priv, box, act);
  pick("details"); document.body.append(d); d.showModal();
}
