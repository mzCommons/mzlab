"""Spectrum view switching, peak selection and Excel clipboard on a loaded demo scan."""
# covers: mzlab/web/spectrum-list.js, mzlab/web/spectrum-list.css, mzlab/web/tabella-picchi.js, mzlab/web/explore.js, mzlab/web/peak-info.js
from playwright.sync_api import expect
from cli_cmd import cli_command
from spectrum_list_csv import check_csv
from spectrum_list_filters import check_filter_scope, check_filtered_marker, check_normalization, check_tied_cutoff
from lib import ROOT, Run, ready, stage, sync_playwright, wait_for_js, frames

SPEC = "E.panels.find(p => p.type === 'spec' && p.tab === E.tab)"
SNAPSHOT = """p => {
    const d = p._a.data[0].d;
    return [p.k, p.level, p.si ?? d.i0, p.zoom, Array.from(d.mz), Array.from(d.y0 || d.y)];
}"""


def pressed(pg):
    """The state of the two switches, as the user sees it: (Plot on, List on)."""
    views = pg.locator(".sl-modes:visible")
    return tuple(views.get_by_role("button", name=n, exact=True).get_attribute("aria-pressed") == "true" for n in ("Plot", "List"))


def switch(pg, target):
    """Reaches "plot", "list" or "both" the way a person does: Plot and List are independent switches."""
    want = dict(plot=(True, False), list=(False, True), both=(True, True))[target]
    views = pg.locator(".sl-modes:visible")
    for name, on in zip(("Plot", "List"), want):
        control = views.get_by_role("button", name=name, exact=True)
        if on and control.get_attribute("aria-pressed") != "true":
            control.click()
    for name, on in zip(("Plot", "List"), want):
        control = views.get_by_role("button", name=name, exact=True)
        if not on and control.get_attribute("aria-pressed") == "true":
            control.click()
    assert pressed(pg) == want, target
    ready(pg)


def check_switches(pg):
    """No "Both" button; Plot and List switch on their own and one of them always stays on."""
    views = pg.locator(".sl-modes:visible")
    assert views.get_by_role("button").all_inner_texts() == ["Plot", "List"]
    plot, lst = (views.get_by_role("button", name=n, exact=True) for n in ("Plot", "List"))
    switch(pg, "plot")
    assert plot.get_attribute("aria-disabled") == "true" and lst.get_attribute("aria-disabled") is None
    tip = pg.locator("#qtip:visible")
    plot.hover(force=True)
    expect(tip).to_have_text("Turn on List before hiding the plot.")
    expect(plot).to_have_attribute("aria-description", tip.inner_text())
    plot.click(force=True)  # the last switch that is on does nothing (aria-disabled, but still a button)
    assert pressed(pg) == (True, False)
    lst.click()
    assert pressed(pg) == (True, True) and pg.evaluate(f"{SPEC}._spectrumList.mode") == "both"
    assert plot.get_attribute("aria-disabled") is None and lst.get_attribute("aria-disabled") is None
    assert not plot.get_attribute("aria-description") and not plot.get_attribute("data-tip")
    plot.click()
    assert pressed(pg) == (False, True) and pg.evaluate(f"{SPEC}._spectrumList.mode") == "list"
    plot.press("Tab")
    expect(lst).to_be_focused()
    expect(tip).to_have_text("Turn on Plot before hiding the list.")
    expect(lst).to_have_attribute("aria-description", tip.inner_text())
    lst.click(force=True)
    assert pressed(pg) == (False, True)
    plot.click()
    assert pressed(pg) == (True, True)
    assert not lst.get_attribute("aria-description") and not lst.get_attribute("data-tip")
    lst.click()
    assert pressed(pg) == (True, False) and pg.evaluate(f"{SPEC}._spectrumList.mode") == "plot"


def check_link(pg, table):
    """Pointer on a peak of the plot -> its row is marked and in view; pointer on a row -> its peak is marked in the plot."""
    switch(pg, "both")
    defaults = pg.evaluate(f"""() => {{
        const p = {SPEC}, {{thr, max}} = p._tp;
        Object.assign(p._tp, {{thr:0, max:5000}});
        p._spectrumList.sync();
        return {{thr, max}};
    }}""")
    rows = table.locator("tbody tr")
    # plot -> list: the tallest peaks are far apart in the list, so the row has to scroll into view
    target = pg.evaluate(f"""() => {{
        const p = {SPEC}, a = p._a, d = a.data[0].d, y = d.y0 || d.y, box = p.cv.getBoundingClientRect();
        const ix = Array.from(d.mz, (_, j) => j).filter(j => d.mz[j] >= a.x0 && d.mz[j] <= a.x1 && y[j] > 0);
        // the peak that is alone within 40 px, so the nearest-peak rule cannot pick another one
        const X = j => a.X(d.mz[j]);
        const lone = ix.filter(j => ix.every(k => k === j || Math.abs(X(k) - X(j)) > 40));
        const pick = lone.sort((u, v) => y[v] - y[u])[0] ?? ix.sort((u, v) => y[v] - y[u])[0];
        return {{j: pick, x: box.left + X(pick), y: box.top + a.Y(d.y[pick] / 2)}};
    }}""")
    pg.mouse.move(target["x"], target["y"])
    wait_for_js(pg, f"document.querySelector('.sl-list tr[data-j=\"{target['j']}\"] button').getAttribute('aria-pressed') === 'true'")
    marked = rows.evaluate_all("rs => rs.filter(r => r.querySelector('button').getAttribute('aria-pressed') === 'true').map(r => +r.dataset.j)")
    assert marked == [target["j"]], (marked, target)
    assert pg.evaluate("""j => {
        const row = document.querySelector(`.sl-list tr[data-j="${j}"]`), s = row.closest(".sl-scroll"), r = row.getBoundingClientRect(), c = s.getBoundingClientRect();
        return r.top >= c.top - 1 && r.bottom <= c.bottom + 1;
    }""", target["j"]), "the marked row is out of view"
    # list -> plot: a row marks its peak, with the pointer and with the keyboard
    other = rows.nth(rows.count() // 2)
    j = int(other.get_attribute("data-j"))
    other.scroll_into_view_if_needed()
    other.locator("th").hover()
    assert pg.evaluate(f"""j => {{
        const p = {SPEC}, mark = p._pkhi;
        return mark && !mark.hidden && Math.abs(parseFloat(mark.style.left) - p.cv.offsetLeft - p._a.X(p._a.data[0].d.mz[j])) < 1;
    }}""", j), "hovering a row did not mark its peak"
    assert other.get_by_role("button").get_attribute("aria-pressed") == "true"
    # a click on a peak copies its m/z; when the clipboard refuses, the fallback gives the focus back to the row that had it: that row must not win
    pg.evaluate("""() => { for (const k of ["writeText", "write"]) navigator.clipboard[k] = () => Promise.reject(new DOMException("refused", "NotAllowedError")); }""")
    try:
        rows.first.get_by_role("button").focus()
        # a finger does not move the focus to the canvas; keep it on the row as a tap does
        pg.evaluate(f"() => {{ window.__keepFocus = e => e.preventDefault(); {SPEC}.cv.addEventListener('mousedown', window.__keepFocus); }}")
        pg.mouse.click(target["x"], target["y"])
        pg.evaluate(f"() => {SPEC}.cv.removeEventListener('mousedown', window.__keepFocus)")
        wait_for_js(pg, "!!document.querySelector('.areacopied') && !document.querySelector('.areacopied').hidden")  # the copy has ended
        ready(pg)
        marked = rows.evaluate_all("rs => rs.filter(r => r.querySelector('button').getAttribute('aria-pressed') === 'true').map(r => +r.dataset.j)")
        assert marked == [target["j"]], ("click on a peak", marked, target["j"])
    finally:
        pg.evaluate("() => { for (const k of ['writeText', 'write']) delete navigator.clipboard[k]; }")
    pg.mouse.move(1, 1)
    pg.evaluate(f"""defaults => {{
        const p = {SPEC};
        Object.assign(p._tp, defaults);
        p._spectrumList.sync();
    }}""", defaults)


def clipboard(pg, table, action, count):
    table.get_by_role("button", name=action, exact=True).click()
    wait_for_js(pg, rf"navigator.clipboard.readText().then(s => s.split('\n').length === {count + 1})")
    return [line.split("\t") for line in pg.evaluate("navigator.clipboard.readText()").splitlines()]


def check_list(pg, table):
    expected = pg.evaluate(f"TABPICCHI.indexedRows({SPEC})")
    rows = table.locator("tbody tr")
    assert rows.count() == len(expected["ix"]) > 1
    assert rows.evaluate_all("rs => rs.map(r => +r.dataset.j)") == expected["ix"]
    shown = pg.evaluate(f"TABPICCHI.indexedRows({SPEC}, 3).body")      # the list shows 3 decimals of the intensity; a copy keeps the 5 of the CSV (`expected`)
    assert rows.evaluate_all("rs => rs.map(r => [...r.cells].map(c => c.textContent))") == shown
    assert rows.evaluate_all("rs => rs.map(r => r.cells[1].dataset.full)") == [r[1] for r in expected["body"]]
    first = rows.first.get_by_role("button")
    first.click()
    first.press("ArrowDown")
    selected = rows.nth(1).get_by_role("button")
    assert selected.evaluate("b => b === document.activeElement")
    assert selected.get_attribute("tabindex") == "0" and first.get_attribute("tabindex") == "-1"
    assert selected.get_attribute("aria-pressed") == "true"
    assert selected.evaluate("""b => {
        return getComputedStyle(b).outlineStyle === 'dashed' &&
            getComputedStyle(b.closest('tr')).outlineStyle === 'solid';
    }"""), "keyboard focus must be distinct from the peak selection"
    assert pg.evaluate(f"""() => {{
        const p = {SPEC}, j = {expected['ix'][1]}, mark = p._pkhi;
        return mark && !mark.hidden && Math.abs(parseFloat(mark.style.left) - p.cv.offsetLeft - p._a.X(p._a.data[0].d.mz[j])) < 1;
    }}""")
    # Drawing labels must not act like pointing at each peak in turn.
    assert pg.evaluate(f"""async () => {{
        const p = {SPEC}, list = p._spectrumList, select = list.select;
        let changes = 0;
        list.select = (...args) => {{ changes++; select(...args); }};
        try {{ await draw(p); }} finally {{ list.select = select; }}
        return changes;
    }}""") == 0, "rendering peak labels moved the selected row"
    assert selected.get_attribute("aria-pressed") == "true"
    assert selected.evaluate("""b => {
        const row = b.closest("tr"), s = getComputedStyle(b);
        return getComputedStyle(row).outlineStyle !== "none" && +s.fontWeight < 600 && s.backgroundColor === "rgba(0, 0, 0, 0)";
    }"""), "the marked row is a box only, no fill or bold on its first cell"
    table.get_by_role("button", name="Intensity", exact=True).click()
    assert table.locator("thead th[aria-sort=ascending]").count() == 1
    y = pg.evaluate(f"({SNAPSHOT})({SPEC})")[-1]
    order = sorted(range(rows.count()), key=lambda i: y[expected["ix"][i]])
    pasted = clipboard(pg, table, "Copy list", rows.count())
    assert pasted[0] == ["m/z", "Intensity", "Rel. (%)"]
    assert pasted[1:] == [expected["body"][i] for i in order]
    pg.evaluate(f"() => {{const p={SPEC}; p._tp.sort='int'; p._spectrumList.sync()}}")
    assert table.locator('th[aria-sort="descending"]').count() == 1
    assert rows.evaluate_all("rs => rs.map(r => +r.dataset.j)") == pg.evaluate(f"TABPICCHI.indexedRows({SPEC}).ix")
    pg.evaluate(f"() => {{const p={SPEC}; p._tp.sort='mz'; p._spectrumList.sync()}}")
    # Rel. (%) sorts too, in the order of Intensity
    table.get_by_role("button", name="Rel. (%)", exact=True).click()
    assert table.locator("thead th[aria-sort=ascending]").evaluate("th => th.textContent") == "Rel. (%)"
    assert rows.evaluate_all("rs => rs.map(r => +r.dataset.j)") == [expected["ix"][i] for i in order]
    table.get_by_role("button", name="Rel. (%)", exact=True).click()
    assert table.locator("thead th[aria-sort=descending]").count() == 1
    assert rows.evaluate_all("rs => rs.map(r => +r.dataset.j)") == [expected["ix"][i] for i in reversed(order)]
    pg.evaluate(f"TABPICCHI.open({SPEC})")
    relative = pg.locator(".tp-pop .sl-options").get_by_label("Rel. (%)")
    relative.press("Space")
    pg.keyboard.press("Escape")
    assert table.locator("thead th[aria-sort=descending]:visible").all_text_contents() == ["Intensity"]
    assert rows.evaluate_all("rs => rs.map(r => +r.dataset.j)") == [expected["ix"][i] for i in reversed(order)]
    copied = clipboard(pg, table, "Copy list", rows.count())
    assert copied[1:] == [expected["body"][i][:2] for i in reversed(order)]
    pg.evaluate(f"TABPICCHI.open({SPEC})")
    relative.check()
    pg.keyboard.press("Escape")
    pg.evaluate(f"() => {{const p={SPEC}; p._tp.sort='mz'; p._spectrumList.sync()}}")


def check_copy_click(pg, table):
    """A click on a value copies it, a click on the m/z copies the whole row for Excel, both with «Copied!»."""
    switch(pg, "both")
    row = table.locator("tbody tr").nth(2)
    cells = row.evaluate("r => [...r.cells].filter(c => !c.hidden).map(c => c.dataset.full ?? c.textContent)")      # what is copied: the intensity keeps its 5 decimals, the list shows 3
    assert len(cells) == 3, cells
    assert row.get_by_role("button").get_attribute("title")
    row.locator("td").nth(0).click()
    wait_for_js(pg, f"navigator.clipboard.readText().then(s => s === {cells[1]!r})")
    wait_for_js(pg, "!!document.querySelector('.areacopied.show')")
    row.locator("th").click()
    wait_for_js(pg, f"navigator.clipboard.readText().then(s => s === {chr(9).join(cells)!r}".replace("\t", "\\t") + ")")
    pg.mouse.move(1, 1)
    # the keyboard: the arrow keys reach the values of a row, Enter copies the one in focus
    prev = None      # first let the peak table finish its own refreshes: a late rebuild of the rows would move the focus
    for _ in range(40):
        frames(pg, 3); cur = table.locator("tbody tr").evaluate_all("rs => rs.map(r => r.dataset.j).join()")
        if cur == prev: break
        prev = cur
    row.get_by_role("button").focus()
    pg.keyboard.press("ArrowRight")
    pg.keyboard.press("ArrowRight")
    peak = row.get_attribute("data-j")
    for delta in (1, -1):  # Rebuild the list without changing its custom sort or dropping the focused peak.
        pg.evaluate(f"delta => {{const p={SPEC}; p._tp.max += delta; p._spectrumList.sync()}}", delta)
        assert pg.evaluate("[document.activeElement.closest('tr')?.dataset.j, document.activeElement.cellIndex]") == [peak, 2]
    assert pg.evaluate("document.activeElement.tagName") == "TD"
    pg.keyboard.press("Enter")
    wait_for_js(pg, f"navigator.clipboard.readText().then(s => s === {cells[2]!r})")
    wait_for_js(pg, "!!document.querySelector('.areacopied.show')")      # the copy has finished, including any focus it gives back
    pg.keyboard.press("ArrowLeft")
    pg.keyboard.press("ArrowLeft")
    assert pg.evaluate("document.activeElement.tagName") == "BUTTON"
    pg.keyboard.press("ArrowDown")
    got = pg.evaluate("document.activeElement.tagName + document.activeElement.closest('tr')?.dataset.j"); want = table.locator("tbody tr").nth(3).get_attribute("data-j"); assert got == "BUTTON" + want, (got, want)
    pg.mouse.move(1, 1)


def check_stacked(pg, table):
    pg.emulate_media(forced_colors="active")
    pg.mouse.move(1, 1)
    defaults = pg.evaluate(f"""() => {{
        const p = {SPEC}, {{thr, max}} = p._tp;
        p.el.style.maxWidth = "500px";
        Object.assign(p._tp, {{thr:0, max:5000}});
        p._spectrumList.sync();
        return {{thr, max}};
    }}""")
    wait_for_js(pg, f"{SPEC}.cv.clientWidth > 0 && {SPEC}.cv.clientWidth <= 500")
    assert table.evaluate("l => l.getBoundingClientRect().top >= l.parentElement.querySelector('canvas').getBoundingClientRect().bottom - 1")
    rows = table.locator("tbody tr")
    assert rows.count() > 50
    rows.first.get_by_role("button").focus()
    for key, row in (("End", rows.last), ("Home", rows.first), ("ArrowDown", rows.nth(1))):
        pg.keyboard.press(key)
        assert row.get_by_role("button").evaluate("""b => {
            const rect = b.getBoundingClientRect(), scroll = b.closest(".sl-scroll");
            return b.matches(":focus-visible") && b.getAttribute("aria-pressed") === "true"
                && getComputedStyle(b).outlineStyle !== "none"
                && rect.top >= scroll.querySelector("thead").getBoundingClientRect().bottom - 1
                && rect.bottom <= scroll.getBoundingClientRect().bottom + 1;
        }"""), key
    pg.emulate_media(forced_colors="none")
    pg.evaluate(f"""defaults => {{
        const p = {SPEC};
        p.el.style.removeProperty("max-width");
        Object.assign(p._tp, defaults);
        p._spectrumList.sync();
    }}""", defaults)


def check_all(pg, table, snapshot):
    mz, intensity = snapshot[-2:]
    peaks = sorted(((m, y) for m, y in zip(mz, intensity) if y > 0), key=lambda pair: (pair[0], -pair[1]))
    assert len(peaks) > table.locator("tbody tr").count()
    pasted = clipboard(pg, table, "Copy all peaks", len(peaks))
    assert pasted[0] == ["m/z", "Intensity", "Rel. (%)"]
    assert len(pasted) == len(peaks) + 1
    assert [float(row[0]) for row in pasted[1:]] == sorted(float(row[0]) for row in pasted[1:])
    assert max(float(row[2]) for row in pasted[1:]) == 100
    expected = pg.evaluate("peaks => peaks.map(([m, y]) => [I18N.num(m, 2), I18N.sciE(y, 5)])", peaks)
    assert [row[:2] for row in pasted[1:]] == expected


def check_restore(pg):
    switch(pg, "both")
    # Emulate an acknowledged save from a second tab while this panel stays open.
    pg.evaluate("""async () => {
        uiSave(true);
        await nbFlight;
        const remote = await (await fetch("api/notebook")).json();
        remote.ui.panels.find(p => p.type === "chrom").note = "newer annotation";
        await fetch("api/notebook", {method:"POST", body:JSON.stringify(remote)});
    }""")
    pg.evaluate(f"TABPICCHI.open({SPEC})")
    controls = pg.locator(".tp-pop .tp-ctl")
    controls.locator('[data-f="thr"]').fill("3.5")
    controls.locator('[data-f="max"]').fill("7")
    controls.locator('[data-f="sort"]').select_option("int")
    controls.locator('[data-f="lab"]').check()
    options = pg.locator(".tp-pop .sl-options")
    options.get_by_label("Relative bars").uncheck()
    options.get_by_label("Rel. (%)").uncheck()
    options.get_by_label("Decimal comma for Excel").check()
    pg.keyboard.press("Escape")
    snapshot = pg.evaluate(f"({SNAPSHOT})({SPEC})")
    expected = pg.evaluate(f"TABPICCHI.indexedRows({SPEC}).ix")
    pg.evaluate("flushAll(); nbFlight")
    stored = pg.evaluate("fetch('api/notebook').then(r => r.json()).then(n => n.ui.panels)")
    assert next(p for p in stored if p["type"] == "chrom")["note"] == "newer annotation"
    record = next(p for p in stored if p["type"] == "spec")
    assert "spectrumView" not in record and "spectrumFilter" not in record
    saved = pg.evaluate("sp => NBP.restoreSpectrum(sp)", record)
    assert saved["spectrumFilter"] == dict(thr=3.5, max=7, sort="int", lab=True)
    assert saved["spectrumView"] == dict(mode="both", bars=False, comma=True, relative=False, delta=False, loss=False)
    pg.reload()
    wait_for_js(pg, f"typeof E !== 'undefined' && {SPEC}?._spectrumList?.mode === 'both'", 60000)
    ready(pg)
    assert pg.evaluate(f"{SPEC}.spectrumSlot") == record["spectrumSlot"]
    pg.evaluate(f"closePanelWithUndo({SPEC})")
    pg.evaluate("HISTORY.undo()")
    wait_for_js(pg, f"{SPEC}?._spectrumList?.mode === 'both'")
    ready(pg)
    listing = pg.locator(".sl-list.sl-plain:visible")
    assert listing.locator("thead th:visible").count() == 2
    assert listing.locator("tbody tr").evaluate_all("rs => rs.map(r => +r.dataset.j)") == expected
    assert listing.locator("thead th[aria-sort=descending]").count() == 1
    assert listing.locator("tbody tr").first.locator("td:visible").count() == 1
    assert pg.evaluate(f"({SNAPSHOT})({SPEC})") == snapshot
    pg.evaluate(f"TABPICCHI.open({SPEC})")
    assert controls.locator('[data-f="thr"]').input_value() == "3.5"
    assert controls.locator('[data-f="max"]').input_value() == "7"
    assert controls.locator('[data-f="sort"]').input_value() == "int"
    assert controls.locator('[data-f="lab"]').is_checked()
    assert options.get_by_label("Decimal comma for Excel").is_checked()
    pg.keyboard.press("Escape")
    # Old and malformed session records must never leave the plot inaccessible.
    malformed = dict(thr="0", max=1.5, sort="other", lab="false", pop={}, tm=1)
    for prefs, filters in ((None, None), (dict(mode="invalid", bars="false", relative=0), malformed)):
        pg.evaluate(f"""sp => {{
            closePanel({SPEC});
            const p = reopenPanel(sp);
            ctl(p); redrawAll();
        }}""", dict(saved, spectrumView=prefs, spectrumFilter=filters))
        wait_for_js(pg, f"{SPEC}?._spectrumList?.mode === 'plot'")
        assert pg.evaluate(f"!{SPEC}.cv.inert")
        pg.evaluate(f"{SPEC}._spectrumList.setMode('list')")
        assert pg.locator(".sl-list:not(.sl-plain):visible thead th:visible").count() == 3
        assert pg.evaluate(f"{SPEC}._tp") == dict(thr=2, max=50, sort="mz", lab=False, pop=None, tm=0)


def check_legacy(pg):
    # Both tabs must derive the slot from the same legacy revision. A later
    # save can change _t, which is part of the slot hash along with _v and index.
    legacy = pg.evaluate("""async () => {
        uiSave(true);
        await nbFlight;
        const remote = await (await fetch("api/notebook")).json();
        for (const p of remote.ui.panels) delete p.spectrumSlot;
        await fetch("api/notebook", {method:"POST", body:JSON.stringify(remote)});
        return remote;
    }""")
    pg.reload()
    wait_for_js(pg, f"typeof E !== 'undefined' && {SPEC}?._spectrumList", 60000)
    ready(pg)
    pg.evaluate("""async () => {
        const remote = await (await fetch("api/notebook")).json();
        if (remote.ui.panels.some(p => p.spectrumSlot)) throw Error("Unexpected migration");
        remote.ui.panels.find(p => p.type === "chrom").note = "new legacy annotation";
        await fetch("api/notebook", {method:"POST", body:JSON.stringify(remote)});
    }""")
    slot = pg.evaluate(f"{SPEC}.spectrumSlot")
    pg.evaluate("id => localStorage.setItem(NOMI.KEY('spectrumPrefs.') + id + '.view', '{')", slot)
    switch(pg, "list")
    pg.evaluate("flushAll(); nbFlight")
    assert pg.evaluate("fetch('api/notebook').then(r => r.json()).then(n => n.ui.panels.find(p => p.type === 'chrom').note)") == "new legacy annotation"
    # Denied persistent storage must not break switching or the live panel.
    assert pg.evaluate(f"""() => {{
        const write = Storage.prototype.setItem, p = {SPEC};
        try {{
            Storage.prototype.setItem = () => {{ throw new DOMException("Denied", "SecurityError"); }};
            p._spectrumList.setMode("both");
            return p._spectrumList.mode === "both" && panelRec(p).spectrumView.mode === "both"
                && !document.querySelector("dialog[open]");
        }} finally {{ Storage.prototype.setItem = write; }}
    }}""")
    return legacy


def check_shared_storage(pg, remote):
    # A lightweight second tab runs the same persistence code against the same origin.
    with pg.expect_popup() as popup:
        pg.evaluate("() => { window.open(new URL('static/nomi.js', location.href)); }")
    other = popup.value
    try:
        other.wait_for_load_state()
        for script in ("nomi.js", "nb-pendiente.js"):
            other.add_script_tag(url=pg.evaluate("s => new URL('static/' + s, location.href).href", script))
        slot = pg.evaluate(f"{SPEC}.spectrumSlot")
        assert other.evaluate("""async n => {
            await NBP.legacySlots(n);
            const p = n.ui.panels.find(p => p.type === "spec");
            p.spectrumFilter = {thr:17, max:5, sort:"int", lab:false};
            NBP.rememberSpectrum(p, "filter");
            return p.spectrumSlot;
        }""", remote) == slot
        got = pg.evaluate("id => NBP.restoreSpectrum({type:'spec', spectrumSlot:id})", slot)
        assert got["spectrumView"]["mode"] == "list" and got["spectrumFilter"]["thr"] == 17
        stale = other.evaluate("id => localStorage.getItem(NOMI.KEY('spectrumPrefs.') + id + '.view')", slot)
        assert stale
        pg.evaluate("QQRESET.ask()")
        pg.click("#resetdlg [data-reset=files]")
        other.evaluate("id => NBP.rememberSpectrum({spectrumSlot:id, spectrumView:{mode:'both'}}, 'view')", slot)
        assert pg.evaluate("Object.keys(localStorage).every(k => !k.startsWith(NOMI.KEY('spectrumPrefs.')))")
        # Simulate the last write of a tab that passed its epoch check just before reset.
        assert other.evaluate("""([id, stale]) => {
            const key = NOMI.KEY("spectrumPrefs.") + id + ".view";
            localStorage.setItem(key, stale);
            try { return NBP.restoreSpectrum({type:"spec", spectrumSlot:id}).spectrumView === undefined; }
            finally { localStorage.removeItem(key); }
        }""", [slot, stale])
    finally:
        other.close()


def check_tablet(pg, listing):
    """Tap measured rows without hover, on the same scan as the desktop checks."""
    snapshot = pg.evaluate(f"({SNAPSHOT})({SPEC})")
    viewport = pg.viewport_size
    session = pg.context.new_cdp_session(pg)
    try:
        session.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
        pg.emulate_media(forced_colors="active")
        pg.set_viewport_size({"width": 740, "height": 1120})
        ready(pg)
        wait_for_js(pg, "matchMedia('(pointer:coarse)').matches && matchMedia('(forced-colors:active)').matches")
        assert listing.evaluate("""l => l.getBoundingClientRect().top >=
            l.parentElement.querySelector('canvas').getBoundingClientRect().bottom - 1""")
        for index in (0, 1):
            row = listing.locator("tbody tr").nth(index)
            button = row.locator("th button")
            button.evaluate("b => b.scrollIntoView({block:'center'})")
            frames(pg)
            box = button.bounding_box()
            assert box["height"] >= 44 and box["width"] >= 44, box
            point = {axis: box[axis] + box[dim] / 2 for axis, dim in (("x", "width"), ("y", "height"))}
            session.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [point]})
            session.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            row.locator('th button[aria-pressed=true]').wait_for(timeout=5000)
            assert listing.locator("tbody button[aria-pressed=true]").count() == 1
            assert row.evaluate("r => parseFloat(getComputedStyle(r).outlineWidth) >= 2")
            assert pg.evaluate(f"""j => {{
                const p = {SPEC}, mark = p._pkhi;
                return mark && !mark.hidden && Math.abs(parseFloat(mark.style.left) - p.cv.offsetLeft - p._a.X(p._a.data[0].d.mz[j])) < 1;
            }}""", int(row.get_attribute("data-j")))
        assert pg.evaluate(f"({SNAPSHOT})({SPEC})") == snapshot
    finally:
        session.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
        session.detach()
        pg.emulate_media(forced_colors="none")
        pg.set_viewport_size(viewport)
        ready(pg)


run = Run(port=9273, wd="/tmp/wd9273")
try:
    with sync_playwright() as pw:
        page = run.page(pw, flow_hidden=True, viewport={"width": 1440, "height": 920})
        page.context.grant_permissions(["clipboard-read", "clipboard-write"])
        stage(page, [ROOT / "mzlab/web/esempi/FullScan-0min.mzML"])
        page.click("text=Load data")
        ready(page)
        wait_for_js(page, f"{SPEC}?._a?.data?.[0]?.d?.mz?.length")
        page.evaluate(f"setActive({SPEC})")
        before = page.evaluate(f"({SNAPSHOT})({SPEC})")
        switch(page, "both")
        listing = page.locator(".sl-list:visible")
        assert page.evaluate(f"{SPEC}.cv.clientWidth > 0")
        check_switches(page)
        switch(page, "both")
        check_filter_scope(page, SPEC)
        check_csv(page, SPEC, before, cli_command())
        check_list(page, listing)
        check_stacked(page, listing)
        check_link(page, listing)
        check_copy_click(page, listing)
        switch(page, "list")
        assert page.evaluate(f"getComputedStyle({SPEC}.cv).visibility === 'hidden' && {SPEC}.cv.inert")
        check_all(page, listing, before)
        switch(page, "plot")
        assert not listing.count() and page.evaluate(f"{SPEC}.cv.clientWidth > 0")
        assert page.evaluate(f"({SNAPSHOT})({SPEC})") == before
        switch(page, "list")
        first_row = listing.locator("tbody tr").first.element_handle()
        page.evaluate(f"TABPICCHI.sync({SPEC})")
        assert first_row.evaluate("row => row.isConnected"), "unchanged data rebuilt the list"
        switch(page, "both")
        check_normalization(listing, SPEC)
        check_tied_cutoff(page, listing, SPEC)
        check_filtered_marker(page, listing, SPEC)
        check_tablet(page, listing)
        page.mouse.move(1, 1)  # Avoid hovering a new row when the scan changes.
        listing.locator("tbody tr").first.get_by_role("button").focus()
        listing.get_by_role("button", name="Copy list", exact=True).focus()
        assert page.evaluate(f"!{SPEC}._pkhi.hidden")
        initial_scan = page.evaluate(f"{SPEC}._a.data[0].d.i0")
        assert page.evaluate(f"stepScan(E.panels.find(q => q.id === {SPEC}.link), 1)")
        wait_for_js(page, f"{SPEC}._a?.data?.[0]?.d?.i0 === {SPEC}.si && {SPEC}.si !== {initial_scan}")
        ready(page)
        assert page.evaluate(f"{SPEC}._pkhi.hidden"), "stale peak marker from previous scan"
        expected = page.evaluate(f"TABPICCHI.indexedRows({SPEC}, 3)")
        current = listing.locator("tbody tr").evaluate_all("rs => rs.map(r => [+r.dataset.j, [...r.cells].map(c => c.textContent)])")
        assert dict(current) == dict(zip(expected["ix"], expected["body"])), "stale rows after a linked scan"
        check_restore(page)
        legacy = check_legacy(page)
        check_shared_storage(page, legacy)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
        print("OK spectrum views, selection, numeric order, copy list and copy all peaks")
finally:
    run.close()
