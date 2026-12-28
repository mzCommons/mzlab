// @ts-strict
// The notice for a file of a version mzLab has never met (new-file-watch.js finds it and loads this module then): one sentence and what the user may share: the
// details, the header (when the engine made one), the whole file. The text that leaves can be read first; nothing leaves before «Share», and one version is asked about once.

/** @type {any} */
const W = window;
const t = (/** @type {string} */ k, /** @type {Record<string, string>} */ p = {}) => (W.I18N ? W.I18N.t(k, p) : k);
const ID = "newfile", ASKED = "mzlab.newfile.asked";
/** `title` and `details` are what leaves with «Info»; `header` is "" when there is none to share.
 * @typedef {{ format: string, version: string, opened: boolean, size: string, title: string, details: [string, string][], header: string }} Novelty */
const LEVELS = ["details", "header", "file"];
/** The private way of docs/users/send-files.md: a message without the file; the answer says how to send it, and the file stays in the private collection. */
const PRIVATE = "https://github.com/mzCommons/mzlab/discussions/new?category=offer-files";
const CSS = `#${ID}{width:min(384px,calc(100vw - 32px));box-sizing:border-box;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:20px;overscroll-behavior:contain}
#${ID} h2{margin:0 40px 8px 0;font-size:1.25rem;line-height:1.25;outline:0}#${ID} p{margin:0 0 20px;font-size:1rem;line-height:1.45}
#${ID} fieldset{border:0;padding:3px;margin:0 0 10px;display:grid;grid-auto-flow:column;grid-auto-columns:1fr;background:var(--soft);border-radius:6px}
#${ID} label{position:relative;display:grid;place-items:center;min-height:36px;border-radius:4px;cursor:pointer;font-size:.9375rem;font-weight:600;color:var(--muted);touch-action:manipulation}#${ID} label:hover{color:var(--ink)}
#${ID} label:has(:checked){background:var(--panel);color:var(--accent);box-shadow:inset 0 0 0 2px var(--accent)}#${ID} label input{position:absolute;inset:0;margin:0;opacity:0;cursor:pointer}#${ID} label:has(:focus-visible){outline:2px solid var(--accent);outline-offset:2px}
@supports not selector(:has(*)){#${ID} label input:is(:checked,:focus-visible){appearance:none;opacity:1;box-sizing:border-box;width:100%;height:100%;border-radius:4px}#${ID} label input:checked{border:2px solid var(--accent)}}
#${ID} summary{cursor:pointer;font-size:.875rem;line-height:1.4;padding:4px 0;color:var(--muted);touch-action:manipulation}#${ID} summary b{color:var(--ink)}#${ID} details a{display:inline-block;padding:6px 0;font-size:.875rem;color:var(--accent)}
#${ID} pre{margin:4px 0;padding:8px 10px;max-height:150px;overflow:auto;background:var(--bg);border-radius:6px;font:12px/1.5 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere}
#${ID} .nf-st{margin:12px 0 0;font-size:.875rem}#${ID} .nf-st:empty{display:none}
#${ID} .nf-go{display:block;width:100%;min-height:40px;margin-top:16px;border:0;border-radius:6px;background:var(--accent);color:var(--on-accent);font:inherit;font-size:1rem;font-weight:600;cursor:pointer;touch-action:manipulation}
#${ID} :is(button,summary,a,pre):focus-visible{outline:2px solid var(--accent);outline-offset:2px}
@media (pointer:coarse){#${ID} label,#${ID} .nf-go{min-height:44px}#${ID} summary,#${ID} details a{padding-block:12px}}`;

/** @param {Novelty} n */
export const body = n => n.details.map(([a, b]) => `${a}: ${b}`).join("\n");
/** The text of level `k`, exactly as it leaves the page. @param {Novelty} n @param {string} k */
export function preview(n, k) {
  const d = `${n.title}\n\n${body(n)}`;
  return k === "details" ? d : k === "header" ? `${d}\n\n${n.header}` : `${d}\n\n${t("newfile.file.preview", { size: n.size })}`;
}
/** One question for each version of a format. @param {Novelty} n */
export const asked = n => { try { return JSON.parse(localStorage.getItem(ASKED) || "[]").includes(`${n.format} ${n.version}`); } catch (_) { return false; } };
/** @param {Novelty} n */
function remember(n) { try { const a = JSON.parse(localStorage.getItem(ASKED) || "[]"); localStorage.setItem(ASKED, JSON.stringify([...new Set([...a, `${n.format} ${n.version}`])])); } catch (_) { /* private mode: asked again next time */ } }

/** Opens the notice; `give(level)` does what the user chose and answers with the words that say how it went; when it throws, its message is shown and the user can try again.
 * @param {Novelty} n @param {(level: string) => Promise<string>} give */
export function open(n, give) {
  if (!document.getElementById(ID + "-st")) { const st = document.createElement("style"); st.id = ID + "-st"; st.textContent = CSS; document.head.append(st); }
  document.getElementById(ID)?.remove();
  const d = document.createElement("dialog"); d.id = ID; d.setAttribute("aria-labelledby", ID + "-h");
  /** @param {string} tag @param {string} [text] @param {string} [cls] */
  const el = (tag, text = "", cls = "") => { const e = document.createElement(tag); if (text) e.textContent = text; if (cls) e.className = cls; return e; };
  const h = el("h2", t("newfile.title")); h.id = ID + "-h"; h.tabIndex = -1; h.autofocus = true;       // read first; Enter on opening shares nothing
  const set = el("fieldset"), box = el("details"), sum = el("summary"), pre = el("pre"), go = /** @type {HTMLButtonElement} */ (el("button", t("newfile.go"), "nf-go")), st = el("p", "", "nf-st"), say = el("p", t(n.opened ? "newfile.opened" : "newfile.closed"));
  set.setAttribute("aria-label", t("newfile.ask")); pre.tabIndex = 0; pre.setAttribute("data-nomark", ""); st.setAttribute("role", "status"); go.setAttribute("type", "button");
  let level = LEVELS[0];
  // one line says who will see it and what it holds; opened, it shows the very text that leaves
  const pick = (/** @type {string} */ k) => { level = k; sum.replaceChildren(el("b", t("newfile.public")), " " + t(`newfile.${k}.what`)); pre.textContent = preview(n, k); };
  for (const k of LEVELS.filter(x => x !== "header" || n.header)) {
    const l = el("label"), i = document.createElement("input"); i.type = "radio"; i.name = ID; i.value = k; i.checked = k === level; i.onchange = () => pick(k);
    l.title = t(`newfile.${k}.tip`); l.append(i, el("span", t(`newfile.${k}`))); set.append(l);
  }
  const ask = document.createElement("a"); ask.href = PRIVATE; ask.target = "_blank"; ask.rel = "noopener"; ask.textContent = t("newfile.private"); ask.title = t("newfile.private.tip");
  box.append(sum, pre, ask);
  go.onclick = async () => {
    go.disabled = true; st.textContent = t("bug.sending");
    try { say.textContent = await give(level); for (const e of [set, box, go, st]) e.remove(); h.textContent = t("newfile.thanks"); h.focus(); }      // sent once: nothing left to press
    catch (e) { st.textContent = /** @type {Error} */ (e).message; go.disabled = false; }
  };
  d.addEventListener("close", () => { remember(n); d.remove(); });
  d.append(h, say, set, box, go, st);       // the X is the one of every dialog (closable.js)
  pick(level); document.body.append(d); d.showModal();
}
