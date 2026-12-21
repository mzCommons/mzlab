"""Everything that opens closes with Esc, a click outside and its X (mzlab/web/closable.js, owner's rule of 9 Dec 2026).
Native <dialog>s get the three ways from closable.js by themselves; a window, pop-up or menu built from a div must register with
CLOSABLE.add (or be listed below with the reason it does not), so a new one cannot slip in without them. tests_e2e/e2e_close_everything.py tries them in a browser."""
import re
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
# a surface built from a div: a dialog, a menu or a list that pops up, or a panel pop-up (sp-pop)
BUILDS = re.compile(r'''setAttribute\("role", "(?:dialog|menu|listbox)"\)|role="(?:dialog|menu)"|className = "sp-pop|class="sp-pop''')
# files that build one but close it another way, with the reason
EXCEPT = {
    "avviso-browser.js": "a notice the page shows by itself (old browser), not something the user opens; it has its X and Esc",
    "tour.js": "the guided tour: its own Skip and Esc; a click on the page is part of the tour",
    "tour-dopo.js": "the invitation and the choice of the tour: their own buttons and Esc",
    "canali.js": "the channel picker of a panel header: Esc (ESC registry) and a click outside; rebuilt with the header, a picker has no X",
    "dda-elenco.js": "a list box of MS2 windows: Esc, Tab and a click outside close it; a picker has no X",
    "combobox.js": "the suggestions under a field: Esc closes the list, a pick or the blur too, and they go with the field",
    "menu-sotto.js": "a submenu: it closes with its menu",
    "disegno-menu.js": "the Draw context menu: closed by the Draw canvas (Esc, click outside)",
    "disegno-barra.js": "the Draw tool flyouts: Esc and a click outside the bar close them",
    "iso-table.js": "the isotope comparison table under a panel header: its Close button and Esc (azioni-esc.js, 26); a click on the spectrum must not close it",
    "explore.js": "the context menu #ctx: its own Esc (from anywhere) and click outside, tried in e2e_close_everything",
}


def builders():
    for f in sorted(WEB.glob("*.js")):
        if f.name in ("elements.js", "closable.js"): continue
        if BUILDS.search(f.read_text(encoding="utf-8")): yield f


def test_every_surface_registers_or_is_excused():
    loose = [f.name for f in builders() if "CLOSABLE?.add(" not in f.read_text(encoding="utf-8") and not EXCEPT.get(f.name)]
    assert loose == [], f"these files build a window or menu that does not register with CLOSABLE.add (closable.js) and have no reason in EXCEPT: {loose}"


def test_exceptions_are_current():
    have = {f.name for f in builders()}
    stale = [n for n, why in EXCEPT.items() if why and n not in have]
    assert stale == [], f"EXCEPT names files that no longer build a surface: {stale}"

