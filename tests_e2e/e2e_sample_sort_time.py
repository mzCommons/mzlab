"""Time sorts the sample view only. Original indices, groups and acquisition order survive."""
# covers: mzlab/web/app-dialogs.css, mzlab/web/columns-samples.js, mzlab/web/shell.js, mzlab/web/groups-tab.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port, show_table, stage, wait_for_js
from synth import write_full


def order(page):
    return page.locator("#flist tr[data-nm]").evaluate_all("rows => rows.map(r => r.dataset.nm[0])")


def snapshot(page):
    return page.evaluate("""() => [ST.files.map(f => [f.name, f.time, f.ugrp]), ST.order,
        E.files.map(f => f.file), E.ugOrder]""")


def check_time_pointer(page):
    # A pointer press does not run the keyboard focus scroll. At the default app
    # width the pinned buttons must leave the time values and the unit visible.
    page.set_viewport_size({"width": 1120, "height": 720})
    table = page.locator("#flist .ldwrap")
    table.evaluate("box => box.scrollLeft = 0")
    fields = table.locator('input[data-k="time"]')
    fields.first.click(position={"x": 8, "y": 10})
    expect(fields.first).to_be_focused()
    for controls in (fields, table.locator("#tunit")):
        assert controls.evaluate_all("""nodes => nodes.length && nodes.every(el => {
            const r = el.getBoundingClientRect();
            return el.contains(document.elementFromPoint(r.right - 2, r.top + r.height / 2));
        })"""), controls
    page.set_viewport_size({"width": 1280, "height": 900})


def check_time_focus(page):
    # The pinned action cells are inside the scroller and can cover an otherwise visible control.
    def exposed(control):
        expect(control).to_be_focused()
        assert control.evaluate("""el => {
            const r = el.getBoundingClientRect();
            return [0.05, 0.5, 0.95].every(f =>
                el.contains(document.elementFromPoint(r.left + f * r.width, r.top + r.height / 2)));
        }"""), control

    page.locator('#flist [data-colsort="order"]').press("Tab")
    exposed(page.locator('#flist [data-colsort="time"]'))
    page.keyboard.press("Tab")
    exposed(page.locator("#tunit"))
    page.locator('#flist .ldwrap').evaluate("box => box.scrollLeft = 0")
    page.locator('#flist select[data-k="type"]').first.press("Tab")
    exposed(page.locator('#flist input[data-k="time"]').first)


def check_study_order(pg, button, header):
    button.press("Space")
    button.press("Enter")
    expect(pg.locator("#flist th[aria-sort]")).to_have_count(0)
    # Series labels may be identical across studies. Phase IDs are local to an experiment.
    pg.evaluate("""() => {
      ST.files.sort((a, b) => a.name.charCodeAt(0) - b.name.charCodeAt(0));
      for (const f of ST.files) {
        const k = f.name.charCodeAt(0) - 65;
        f.ugrp = "First"; f.role = "sample"; f.time = [10, 2, null, 2, 1, 10, 2][k];
        const g = E.files.find(x => x.file === f.name);
        const cx = {series: "same", experiment_id: "XYXXXYY"[k], phase_id: "ppppqpq"[k]};
        Object.assign(g, {time: f.time, role: f.role, ugrp: f.ugrp, cx});
      }
      renderFiles();
    }""")
    before = snapshot(pg), pg.evaluate("E.files.map(f => f.cx)")
    for key, direction, expected in (("Enter", "ascending", "DACEBFG"), ("Space", "descending", "ADCEFBG")):
        button.press(key)
        expect(header).to_have_attribute("aria-sort", direction)
        expect(button).to_be_focused()
        assert order(pg) == list(expected), order(pg)
        assert (snapshot(pg), pg.evaluate("E.files.map(f => f.cx)")) == before
    button.press("Enter")
    assert order(pg) == list("ABCDEFG")


r = Run(port=free_port(), wd="/tmp/wd_sample_sort_time")
try:
    with TemporaryDirectory() as folder, sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1280, "height": 900})
        paths = [Path(folder) / f"{name}.mzML" for name in [*"ABCDEF", "G" + "_LongSampleName" * 8]]
        for i, path in enumerate(paths):
            write_full(path, i, seed=i)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.every(f => f.prop) && window.GROUPSTAB && window.COLS")
        show_table(pg)
        saved = snapshot(pg)
        check_time_pointer(pg)
        check_time_focus(pg)
        pg.set_viewport_size({"width": 820, "height": 1180})
        pg.locator("#backwork").click()
        expect(pg.locator("#wtable")).to_be_hidden()
        expect(pg.locator("#samptab")).to_be_hidden()
        show_table(pg)
        expect(pg.locator('#flist [data-colsort="time"]')).to_be_visible()
        check_time_focus(pg)
        assert snapshot(pg) == saved
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.evaluate("""() => {
          E.ugOrder = ['First', 'Second'];
          for (const f of ST.files) {
            const k = f.name.charCodeAt(0) - 65;
            f.ugrp = k < 5 ? 'First' : 'Second';
            f.tc = 1; f.gT = false; f.ed = 1;
            f.role = k === 4 ? 'dark' : 'sample';
            f.time = [10, 2, null, 2, -3, 10, 2][k];
            const g = E.files.find(x => x.file === f.name);
            Object.assign(g, { time: f.time, role: f.role, ugrp: f.ugrp });
          }
          renderFiles();
        }""")
        before, original = snapshot(pg), order(pg)
        assert original == list("ABCDEFG"), original
        button = pg.locator('#flist [data-colsort="time"]')
        header = pg.locator("#flist th:has(#tunit)")
        for key, direction, expected in (("Enter", "ascending", "EBDACGF"), ("Space", "descending", "EABDCFG")):
            button.press(key)
            expect(header).to_have_attribute("aria-sort", direction)
            expect(button).to_be_focused()
            assert order(pg) == list(expected), order(pg)
            assert snapshot(pg) == before
        initial_unit = pg.locator("#tunit").input_value()
        pg.select_option("#tunit", "h")
        assert order(pg) == list("EABDCFG"), (order(pg), snapshot(pg), before)
        assert snapshot(pg) == before
        button.press("Enter")
        expect(pg.locator("#flist th[aria-sort]")).to_have_count(0)
        assert order(pg) == original
        assert snapshot(pg) == before
        pg.select_option("#tunit", initial_unit)
        field = pg.locator('#flist input[data-k=time][data-i="0"]')
        original_time = field.input_value()
        field.fill("invalid")
        field.press("Tab")
        expect(field).to_have_attribute("aria-invalid", "true")
        expect(field).not_to_be_focused()
        error = pg.locator('#flist [role=alert]')
        expect(error).to_be_visible()
        expect(error).to_have_text(pg.evaluate("I18N.t('load.table.num.bad')"))
        expect(field).to_have_attribute("aria-describedby", error.get_attribute("id"))
        assert snapshot(pg) == before
        field.fill(original_time)
        field.press("Tab")
        expect(error).to_have_count(0)
        expect(pg.locator('#flist [aria-invalid=true]')).to_have_count(0)
        expect(pg.locator('#flist [aria-describedby^="sample-error-"]')).to_have_count(0)
        after = snapshot(pg)
        assert sorted(after[0]) == sorted(before[0])
        assert after[1:] == before[1:]
        # Interleaved experiments within a user group keep their first-seen order.
        pg.locator("#wtable .samphead b").click()      # out of the table: rows held while the focus was in them are sorted now
        wait_for_js(pg, "[...document.querySelectorAll('#flist tbody .ldname')].map(e => e.title[0]).join('') === 'EBDACGF'")
        pg.evaluate("""() => {
          for (const f of E.files) {
            f.cx = {...f.cx, series: "ACE".includes(f.file[0]) ? "one" : "two"};
          }
          renderFiles();
        }""")
        saved, unsorted = snapshot(pg), order(pg)
        series = pg.evaluate("E.files.map(f => f.cx.series)")
        for key, expected in (("Enter", "EACBDGF"), ("Space", "EACBDFG"), ("Enter", unsorted)):
            button.press(key)
            expect(button).to_be_focused()
            assert order(pg) == list(expected), order(pg)
            assert snapshot(pg) == saved
            assert pg.evaluate("E.files.map(f => f.cx.series)") == series
            if expected == "EACBDGF":
                # An earlier secondary or empty channel must not supply the experiment.
                assert pg.evaluate("""() => {
                  const files = E.files;
                  try {
                    E.files = [
                      {file:"A.mzML#secondary",lv:2,cx:{series:"two"}},
                      {file:"C.mzML#empty",kind:"empty",cx:{series:"two"}},
                      ...files
                    ];
                    const rows = [..."ABCDEFG"].map(c => ({f:ST.files.find(f => f.name[0] === c)}));
                    COLS.orderTimes(rows);
                    return rows.map(({f}) => f.name[0]).join("");
                  } finally { E.files = files; }
                }""") == expected
        # Missing times sort last within their own phase, including dark controls.
        pg.evaluate("""() => {
          ST.files.find(f => f.name === "C.mzML").role = "dark";
          E.files.find(f => f.file === "C.mzML").role = "dark";
          renderFiles();
        }""")
        saved = snapshot(pg)
        for key, expected in (("Enter", "ECABDGF"), ("Space", "ECABDFG"), ("Enter", unsorted)):
            button.press(key)
            expect(button).to_be_focused()
            assert order(pg) == list(expected), order(pg)
            assert snapshot(pg) == saved
        picker = pg.get_by_role("combobox", name="Filter by sample series")
        expect(picker).to_be_visible()
        visible = pg.locator("#flist tr[data-nm]:visible")
        picker.focus()
        picker.press("ArrowDown")
        expect(picker).to_have_value("one")
        expect(visible).to_have_count(3)
        expect(pg.locator("#flist .tg-head:visible")).to_have_count(1)
        button.press("Enter")
        expect(button).to_be_focused()
        expect(picker).to_have_value("one")
        assert visible.evaluate_all("rows => rows.map(r => r.dataset.nm[0])") == list("ECA")
        fold = pg.locator('#flist [data-fold="First"]')
        fold.click()
        expect(fold).to_be_visible()
        picker.select_option("two")
        expect(visible).to_have_count(2)
        picker.select_option("")
        expect(visible).to_have_count(2)
        fold.click()
        expect(visible).to_have_count(7)
        assert snapshot(pg) == saved
        check_study_order(pg, button, header)
        print("Time sorting preserves groups, ties, missing values, units and underlying order.")
finally:
    r.close()
