// @ts-strict
// «Libraries» tab: a redraw (libraries read, checks answered, a search ended) replaces every control. The one the user is on keeps the focus and the text not yet confirmed.

/** Call before the redraw of `host`; the function returned puts the focus back after it, unless something else took it. @returns {() => void} */
export function holdFocus(/** @type {HTMLElement} */ host) {
  const old = /** @type {HTMLInputElement | null} */ (document.activeElement);
  if (!old || !old.id || !host.contains(old)) return () => {};
  const text = old.tagName === "INPUT" && old.type === "text", typed = text && old.value !== old.defaultValue ? old.value : null, at = text ? [old.selectionStart, old.selectionEnd] : null;
  return () => {
    const now = /** @type {HTMLInputElement | null} */ (host.querySelector("#" + CSS.escape(old.id)));
    if (!now || (document.activeElement && document.activeElement !== document.body)) return;
    now.focus({ preventScroll: true });
    if (typed !== null && typed !== now.value) {
      now.value = typed;
      now.addEventListener("blur", () => { if (now.isConnected && now.value === typed) now.dispatchEvent(new Event("change", { bubbles: true })); }, { once: true });      // a value set by a script gives no «change» of its own
    }
    if (at) now.setSelectionRange(at[0], at[1]);
  };
}
