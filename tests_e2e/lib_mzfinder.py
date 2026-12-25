"""Pages that load the mzFinder package: open_mzfinder, and one_load for a page made without lib.Run. Tests import both from lib.py."""


def one_load(pg):
    """Call it before the first goto of a page made without Run: it turns off the one reload of a first visit (browser.js isolateOnce), which can land in the middle of the test."""
    pg.add_init_script("try{sessionStorage.setItem('mzlab.coiReload',new URLSearchParams(location.search).get('ripn')||'1');}catch(_){}")


def open_mzfinder(pg, host="tp-right", timeout=120000, page=False):
    """Loads the mzFinder package of the page (what Flow and the shared views use) and adds an empty #<host> div where a test mounts a component by hand."""
    pg.wait_for_function("!!window.QTOOLS && typeof window.QTOOLS.ensure === 'function'", timeout=timeout)
    if not pg.evaluate("window.crossOriginIsolated || !!sessionStorage.getItem('mzlab.coiReload')"): raise RuntimeError("the page can still reload on its own: call lib.one_load(page) before goto")
    pg.evaluate("() => window.QTOOLS.ensure()")
    pg.wait_for_function("!!window.TPTAB && !!window.TPLAZY", timeout=timeout)
    # the Data view stays visible now and its one-shot decorative leaf (9 s) would keep `getAnimations()` busy: reduced motion, as the a11y setting does
    pg.evaluate("() => document.documentElement.setAttribute('data-a11y-reduce', '1')")
    # page=True: the host is a full-screen scrolling page of its own (the table tests measure rows against the viewport)
    pg.evaluate("([h, page]) => { if (document.getElementById(h)) return; const o = document.createElement('div'); o.className = 'tp'; o.style.display = 'block'; if (page) o.style.cssText += ';position:fixed;inset:0;overflow:auto;z-index:2147483000;background:var(--bg,#fff)'; const d = document.createElement('div'); d.id = h; o.appendChild(d); document.body.appendChild(o); if (window.TPHELP) window.TPHELP.attach(o); }", [host, page])
