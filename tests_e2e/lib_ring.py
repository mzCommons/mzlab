"""The focus ring of every control in view is whole: no scrolling or clipping box around the control cuts it.
Used by e2e_flow_button.py (the Flow page) and e2e_anelli.py (the bars of Data)."""

# For each control: focus it, take its box with the ring, compare it with each box around it that clips. A side that scrolling can still show does not count.
SCAN = """root => {
  const cut = [], zoom = root.offsetWidth ? root.getBoundingClientRect().width / root.offsetWidth : 1; let n = 0;   // a zoomed page: the boxes are in screen px, the styles are not
  for (const e of root.querySelectorAll('a[href], button, input, select, textarea, summary, [tabindex]')) {
    if (e.disabled || e.tabIndex < 0 || !e.getClientRects().length || e.closest('[inert]')) continue;
    e.focus({focusVisible: true});
    if (document.activeElement !== e) continue;
    n++;
    const s = getComputedStyle(e), wide = s.outlineStyle === 'none' ? 0 : Math.max(parseFloat(s.outlineWidth), s.outlineStyle === 'auto' ? 2 : 0);
    const ring = wide ? Math.max(0, wide + parseFloat(s.outlineOffset)) * zoom : 0, r = e.getBoundingClientRect();
    for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
      const o = getComputedStyle(p), x = o.overflowX !== 'visible', y = o.overflowY !== 'visible';
      if (!x && !y) continue;
      const b = p.getBoundingClientRect(), left = b.left + p.clientLeft * zoom, top = b.top + p.clientTop * zoom, w = p.clientWidth * zoom, h = p.clientHeight * zoom;
      const goX = /auto|scroll/.test(o.overflowX), goY = /auto|scroll/.test(o.overflowY);
      const restX = goX ? (p.scrollWidth - p.clientWidth - p.scrollLeft) * zoom : 0, restY = goY ? (p.scrollHeight - p.clientHeight - p.scrollTop) * zoom : 0;
      const out = Math.max(
        x ? left - (r.left - ring) - (goX ? p.scrollLeft * zoom : 0) : 0, x ? r.right + ring - (left + w) - restX : 0,
        y ? top - (r.top - ring) - (goY ? p.scrollTop * zoom : 0) : 0, y ? r.bottom + ring - (top + h) - restY : 0);
      if (out > 0.6) cut.push(`${e.id || e.tagName} "${(e.getAttribute('aria-label') || e.textContent).trim().slice(0, 30)}": ${out.toFixed(1)} px cut by ${p.id || p.className || p.tagName}`);
      if (goX && p.scrollWidth > p.clientWidth + 1 || goY && p.scrollHeight > p.clientHeight + 1) break;   // it brings the control into view by itself
    }
  }
  return {n, cut};
}"""


def check_rings(root, least=1):
    """`root` is a locator. The focus goes back to where it was."""
    root.page.evaluate("window.ringBefore = document.activeElement")
    found = root.evaluate(SCAN)
    root.page.evaluate("window.ringBefore?.focus()")
    assert found["n"] >= least, found
    assert not found["cut"], found["cut"]
