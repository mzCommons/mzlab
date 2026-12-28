"""Data icons align with their controls and follow the current theme and pressed state.
Check the loaded toolbar at mouse and touch sizes, including the spectrum crosshair."""
# covers: mzlab/web/app.css, mzlab/web/app-header.css, mzlab/web/index.html, mzlab/web/explore.js, mzlab/web/icons-modi.js
import re

from playwright.sync_api import expect
from lib import BROWSER, Run, frames, mz, open_first, ready, stage, sync_playwright

GEOMETRY = """() => {
  const issues = [];
  for (const b of document.querySelectorAll('#sb-toggle,#fs-btn,#np-set,#stbar .tb,#newrun,#tools button,.pnl .hd .ci,.pnl .hd .bt')) {
    const s = b.querySelector('svg');
    if (!s || !s.getClientRects().length) continue;
    const id = b.id || b.dataset.a || b.dataset.cmd || b.className;
    if (id === 'sb-toggle') {
      const frame = s.querySelector('rect').getBBox(), mark = s.querySelector('path').getBBox();
      if (mark.x >= frame.x + frame.width / 2 || mark.y <= frame.y ||
          mark.y + mark.height >= frame.y + frame.height ||
          Math.abs(mark.y + mark.height / 2 - frame.y - frame.height / 2) > 0.1)
        issues.push([id, 'left mark must be centered vertically and clear the frame']);
    }
    const r = b.getBoundingClientRect(), i = s.getBoundingClientRect();
    const x = (i.left + i.right - r.left - r.right) / 2, y = (i.top + i.bottom - r.top - r.bottom) / 2;
    if (Math.abs(y) > 1 || (!b.innerText.trim() && Math.abs(x) > 1)) issues.push([id, x, y]);
    if (b.matches('#np-method,[data-a=dl],[data-a=max]') && s.getAttribute('aria-hidden') !== 'true') issues.push([id, 'decorative SVG']);
    if (!b.innerText.trim() && !(b.ariaLabel || b.title)) issues.push([id, 'unnamed']);
    if (b.matches('#stbar .tb')) {
      for (const path of s.querySelectorAll(':scope > :is(path,rect,circle,line,polyline):not([stroke-width])')) {
        const style = getComputedStyle(path);
        const width = b.dataset.cmd === 'ptable' && path.matches('rect') ? '1.1px' : '1.55px';
        if (style.vectorEffect !== 'non-scaling-stroke' || style.strokeWidth !== width) issues.push([id, 'toolbar stroke']);
      }
    }
    if (b.matches('#sb-toggle,#fs-btn,[data-a=dl],[data-a=max]')) {
      const shape = getComputedStyle(s.firstElementChild);
      if (shape.vectorEffect !== 'non-scaling-stroke' || shape.strokeLinecap !== 'round') issues.push([id, 'stroke']);
    }
  }
  return issues;
}"""

COLORS = """() => {
  const issues = [], probe = document.createElement('span');
  document.body.append(probe);
  for (const id of ['#sb-toggle', '#stbar [data-cmd=file]', '#np-set', '#np-undo', '[data-a=xicp]']) {
    const b = document.querySelector(id), s = b.querySelector('svg');
    const active = b.getAttribute('aria-pressed') === 'true';
    probe.style.color = active ? 'var(--accent)' : 'var(--muted)';
    const expected = getComputedStyle(probe).color;
    if (getComputedStyle(s).color !== expected) issues.push([id, active, expected, getComputedStyle(s).color]);
    if (b.closest('#stbar') && (getComputedStyle(b).boxShadow !== 'none') !== active) issues.push([id, 'pressed marker']);
    if (active && id === '[data-a=xicp]') {
      probe.style.background = 'var(--tint)';
      if (getComputedStyle(b).backgroundColor !== getComputedStyle(probe).backgroundColor) issues.push([id, 'tint']);
    }
  }
  probe.remove();
  return issues;
}"""

def forced_marker(page, toggle, pressed):
    button = page.locator("#stbar [data-cmd=file]")
    expect(button).to_be_visible()
    expect(button).to_have_attribute("aria-pressed", pressed)
    size = button.evaluate("b => [b.offsetWidth, b.offsetHeight]")
    page.emulate_media(forced_colors="active")
    try:
        frames(page)
        assert page.evaluate("matchMedia('(forced-colors: active)').matches")
        for target in (button, toggle):
            target.focus()
            expect(target).to_be_focused()
            marked = button.evaluate("""b => {
                const mark = getComputedStyle(b, '::after');
                return mark.content !== 'none' && mark.borderBlockEndStyle === 'solid' &&
                    parseFloat(mark.borderBlockEndWidth) >= 2 && mark.borderBlockEndColor === getComputedStyle(b).color;
            }""")
            assert marked == (pressed == "true"), (pressed, target, marked)
            assert button.evaluate("b => [b.offsetWidth, b.offsetHeight]") == size
    finally:
        page.emulate_media(forced_colors="none")
        frames(page)


with sync_playwright() as pw:
    for touch, widths in [(False, (1440, 1280, 500)), (True, (1024, 768))]:
        run = Run(port=8986, wd="/tmp/wd_data_icons")
        try:
            page = run.page(pw, touch=touch, viewport={"width": widths[0], "height": 900})
            stage(page, [mz("B_FullMass-t0")])
            open_first(page)
            ready(page)
            page.wait_for_selector("[data-a=xicp]", state="attached")
            for selector in ("#sb-toggle", "#np-set", "#fs-btn", "#np-undo", "[data-a=dl]", "[data-a=max]"):
                expect(page.locator(selector).first).to_have_accessible_name(re.compile(r"\S"))
            for width in widths:
                page.set_viewport_size({"width": width, "height": 1024 if width == 768 else 800})
                frames(page, 4)
                issues = page.evaluate(GEOMETRY)
                assert not issues, (width, issues)
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
                if width != widths[0]:
                    continue
                toggle = page.locator("#sb-toggle")
                initial = toggle.get_attribute("aria-pressed")
                for pressed in ("false" if initial == "true" else "true", initial):
                    if touch:
                        toggle.tap()
                    else:
                        toggle.focus()
                        page.keyboard.press("Tab")
                        page.keyboard.press("Shift+Tab")
                        assert toggle.evaluate("b => b.matches(':focus-visible') && getComputedStyle(b).outlineStyle !== 'none'")
                        page.keyboard.press("Space")
                    frames(page, 4)
                    expect(toggle).to_have_attribute("aria-pressed", pressed)
                    for theme, tone, bg in [("dark", "", ""), ("light", "", "hc"), ("dark", "", "hc"), ("light", "slate", "")]:
                        page.evaluate("d => { Object.assign(document.documentElement.dataset, d); }",
                                      {"theme": theme, "tone": tone, "a11yBg": bg})
                        frames(page)
                        issues = page.evaluate(COLORS)
                        assert not issues, (width, pressed, theme, bg, issues)
                    if BROWSER == "chromium" and not touch:
                        forced_marker(page, toggle, pressed)
            assert not [e for e in run.errs if e[0] in ("pageerror", "console.error")], run.errs
        finally:
            run.close()
