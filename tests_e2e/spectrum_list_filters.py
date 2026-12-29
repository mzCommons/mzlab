"""Filtered spectrum row ordering, empty results and marker lifetime."""


def check_tied_cutoff(pg, listing, spec):
    # Swap the rendered scan only for this synchronous check, so a redraw
    # cannot replace the fixture or leave synthetic data in the live panel.
    copy = listing.get_by_role("button", name="Copy list", exact=True)
    all_peaks = listing.get_by_role("button", name="Copy all peaks", exact=True)
    result = listing.evaluate(f"""(list, [copy, all]) => {{
        const p = {spec}, original = p._a, filters = p._tp, zoom = p.zoom;
        const d = {{mz:[100, 101, 102, 103], y:[50, 100, 50, 50]}};
        const read = () => {{
            p._spectrumList.sync();
            return [Array.from(list.querySelectorAll("tbody tr"), r => +r.dataset.j),
                    copy.disabled, all.disabled];
        }};
        try {{
            p.zoom = null;
            p._a = {{...original, data:[{{...original.data[0], d}}], lbls:[], _ptop:null}};
            p._tp = {{thr:50, max:2, sort:"int", lab:false}};
            const tied = read();
            p._tp.lab = true;
            const empty = read();
            Object.assign(p._tp, {{lab:false, sort:"mz"}});
            return [tied, empty, read()];
        }} finally {{
            p._a = original;
            p._tp = filters;
            p.zoom = zoom;
            p._spectrumList.sync();
        }}
    }}""", [copy.element_handle(), all_peaks.element_handle()])
    assert result == [[[1, 0], False, False], [[], True, False], [[0, 1], False, False]]


def check_filtered_marker(pg, listing, spec):
    pg.mouse.move(1, 1)
    defaults = pg.evaluate(f"""() => {{
        const p = {spec}, {{sort, max}} = p._tp;
        Object.assign(p._tp, {{sort:"int", max:10}});
        p._spectrumList.sync();
        return {{sort, max}};
    }}""")
    rows = listing.locator("tbody tr")
    target = rows.nth(1)
    peak = target.get_attribute("data-j")
    target.get_by_role("button").focus()
    listing.get_by_role("button", name="Copy list", exact=True).focus()
    left = pg.evaluate(f"{spec}._pkhi.style.left")
    pg.evaluate(f"() => {{ const p = {spec}; p._tp.sort = 'mz'; p._spectrumList.sync(); }}")
    assert listing.locator(f'tbody tr[data-j="{peak}"] button').get_attribute("aria-pressed") == "true"
    assert pg.evaluate(f"!{spec}._pkhi.hidden && {spec}._pkhi.style.left") == left
    pg.evaluate(f"() => {{ const p = {spec}; p._tp.max = 1; p._spectrumList.sync(); }}")
    assert rows.count() == 1 and rows.first.get_attribute("data-j") != peak
    assert pg.evaluate(f"{spec}._pkhi.hidden"), "marker survived removal of the selected peak"
    pg.evaluate(f"() => {{ const p = {spec}; p._tp.max = 10; p._spectrumList.sync(); }}")
    listing.locator(f'tbody tr[data-j="{peak}"] button').focus()
    listing.get_by_role("button", name="Copy list", exact=True).focus()
    assert pg.evaluate(f"""() => {{
        const p = {spec};
        PEAKINFO.stick(p, {{px:40, y0:4, y1:24}});
        const before = p._pkhi.style.cssText;
        p._tp.max = 1;
        p._spectrumList.sync();
        return !p._pkhi.hidden && p._pkhi.style.cssText === before;
    }}"""), "a newer marker belongs to the plot"
    pg.evaluate(f"v => {{ const p = {spec}; Object.assign(p._tp,v); p._spectrumList.sync(); }}", defaults)


def check_normalization(listing, spec):
    # A zoomed redraw can reuse the scan arrays while the 100% reference changes.
    snapshots = listing.evaluate(f"""list => {{
        const p = {spec}, saved = {{_a:p._a, _tp:p._tp, zoom:p.zoom, nrm:p.nrm}};
        const scan = {{...p._a.data[0], d:{{mz:[100, 110], y:[100, 50]}}}};
        function read(mode) {{
            p.nrm = mode;
            p._a = {{...saved._a, data:[scan], x0:105, x1:115, _ptop:null}};
            p._spectrumList.sync();
            const ref = list.querySelector('.sl-reference');
            if (!ref || ref.clientWidth <= 1 || !ref.clientHeight || ref.scrollWidth > ref.clientWidth)
                throw Error("the intensity reference must be visible and fit the list");
            return [Number(list.querySelector('tbody tr').cells[2].textContent),
                    ref.innerText];
        }}
        try {{
            p.zoom = [105, 115];
            p._tp = {{thr:20, max:10, sort:"mz", lab:false}};
            return [read("view"), read("scan"), read("all"), read(null)];
        }} finally {{
            Object.assign(p, saved);
            p._spectrumList.sync();
        }}
    }}""")
    assert [value for value, _ in snapshots] == [100, 50, 50, 100], snapshots
    visible, whole = listing.evaluate("() => [I18N.t('slist.zoom'), I18N.t('slist.all')]")
    unit = listing.evaluate("() => I18N.t('axis.intensity')")
    expected = [visible, whole, whole, visible]
    assert [label for _, label in snapshots] == [f"{unit} · {label}" for label in expected], snapshots


def check_filter_scope(pg, spec):
    """Copy list settings only on request. Undo restores the target, not the source."""
    pg.evaluate(f"""async () => {{
        const p = {spec};
        window.peer = addPanel('spec', {{tab:p.tab, k:p.k, level:p.level, r0:p.r0, r1:p.r1,
            si:p.si ?? p._a.data[0].d.i0, full:true, h:300, w:hostWidth(), x:0, y:999}});
        relayout();
        await draw(peer);
    }}""")
    pg.wait_for_function("peer._spectrumList && peer._a?.data?.length")
    pg.evaluate(f"setActive({spec}); TABPICCHI.open({spec})")
    pop = pg.locator(".tp-pop")
    limit = pop.locator('[data-f="max"]')
    initial = limit.input_value()
    target = pop.get_by_label("Copy filters to…")
    apply = pop.get_by_role("button", name="Apply filters")
    assert apply.is_disabled()
    before = pg.evaluate("TABPICCHI.filters(TABPICCHI.state(peer))")
    limit.fill("8")
    target.select_option(pg.evaluate("String(peer.id)"))
    assert pg.evaluate("TABPICCHI.filters(peer._tp)") == before
    apply.press("Enter")
    assert pg.evaluate("peer._tp.max") == 8
    pg.evaluate("HISTORY.undo()")
    assert pg.evaluate("TABPICCHI.filters(peer._tp)") == before
    assert limit.input_value() == "8"
    pg.evaluate("HISTORY.redo()")
    assert pg.evaluate("peer._tp.max") == 8
    pop.get_by_role("button", name="Reset filters").press("Enter")
    assert limit.input_value() == initial and pg.evaluate("peer._tp.max") == 8
    pg.evaluate("HISTORY.undo()")
    assert limit.input_value() == "8"
    pg.evaluate("HISTORY.redo()")
    pg.keyboard.press("Escape")
    pg.evaluate("closePanel(peer); delete window.peer; relayout()")
