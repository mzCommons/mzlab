"""The MSP library editor of the Library window, with the engine: list, correct, edit a record, duplicates, filters, save; «My lab» opened and saved in place; closing with unsaved changes."""
# covers: mzlab/web/libreria-editor.js, mzlab/web/libreria-msp.js, mzlab/web/libreria-corpo.js, mzlab/web/libreria-ms1.js
from lib import Run, free_port, sync_playwright, wait_for_js

# Invented records, not from any real library.
LIB = """Name: Alpha
PrecursorMZ: 177.1022
Precursor_type: [M+H]+
Ion_mode: P
Lab_code: 7
Num Peaks: 3
60.51 100
70.52 40
80.53 33.3

Name: alpha
PrecursorMZ: 177.1023
Precursor_type: [M+H]+
Ion_mode: P
Num Peaks: 3
60.51 99
70.52 41
80.53 31

Name: Beta
Precursor_type: [M-H]-
Formula: C10H12N2O
Num Peaks: 2
80.5 9
50.5 100
"""


def state(pg, record):
    return pg.locator(f"#mspedit tr[data-record='{record}'] td.st").inner_text()


def saved(pg, button):
    with pg.expect_download() as d:
        pg.locator("#mspedit").get_by_role("button", name=button, exact=True).click()
    return d.value.suggested_filename, d.value.path().read_text()


def summary(pg, text):
    pg.locator("#mspedit [role=status]").filter(has_text=text).wait_for()


def edit_file(pg):
    ed = pg.locator("#mspedit")
    ed.locator("input[type=file]").set_input_files(files=[{"name": "lab.msp", "mimeType": "text/plain", "buffer": LIB.encode()}])
    summary(pg, "3 records: 3 kept (1 changed), 0 left out.")
    assert state(pg, 1) == "" and "peak order" in state(pg, 3) and "precursor from formula" in state(pg, 3), state(pg, 3)
    ed.get_by_label("Remove duplicates").check()
    summary(pg, "2 kept (1 changed), 1 left out.")
    assert state(pg, 2).startswith("duplicate of 1"), state(pg, 2)
    # the fields of a record, with the keyboard
    ed.get_by_role("button", name="Beta").press("Enter")
    assert ed.get_by_label("Name", exact=True).evaluate("el => el === document.activeElement")
    ed.get_by_label("Name", exact=True).fill("Gamma")
    ed.get_by_label("Collision energy").fill("40 eV")
    ed.get_by_label("Collision energy").press("Enter")
    ed.get_by_role("button", name="Gamma").wait_for()
    assert "your edit" in state(pg, 3)
    ed.get_by_role("button", name="Close record").click()
    assert ed.get_by_role("button", name="Gamma").evaluate("el => el === document.activeElement")
    ed.locator("#mspedit-show").select_option("changed")
    wait_for_js(pg, "document.querySelectorAll('#mspedit tbody tr').length === 1")
    name, text = saved(pg, "Save MSP")
    assert name == "lab edited.msp" and text.startswith("Name: Alpha\nPrecursorMZ: 177.1022\nPrecursor_type: [M+H]+\nIon_mode: P\nLab_code: 7\nNum Peaks: 3\n60.51 100\n"), text
    assert "Name: Gamma\n" in text and "Collision_energy: 40 eV\n" in text and "Ion_mode: N\nNum Peaks: 2\n50.5 100\n80.5 9\n" in text and "Name: alpha" not in text, text
    # a filter that leaves nothing: no file to save
    ed.get_by_label("At least this many peaks").fill("50")
    ed.get_by_label("At least this many peaks").press("Tab")
    summary(pg, "0 kept")
    assert ed.get_by_role("button", name="Save MSP").is_disabled()
    # A replacement must be explicit, even for unsaved filter changes.
    # a file of another kind says why
    ed.locator("input[type=file]").set_input_files(files=[{"name": "x.mgf", "mimeType": "text/plain", "buffer": b"BEGIN IONS\nEND IONS\n"}])
    pg.locator("#askdlg #askok").click()
    summary(pg, "MSP libraries (.msp) only")
    fits = "(() => { const d = document.querySelector('#mspedit'), r = d.getBoundingClientRect(); return d.scrollWidth <= d.clientWidth && r.right <= innerWidth && r.bottom <= innerHeight; })()"
    assert pg.evaluate(fits)


def edit_my_lab(pg):
    ed = pg.locator("#mspedit")
    ed.get_by_role("button", name="My lab (2)").click()
    summary(pg, "2 records: 2 kept (0 changed), 0 left out.")
    ed.get_by_role("button", name="m/z 177.1022 RT 2").click()
    ed.get_by_label("Name", exact=True).fill("Invented acid")
    ed.get_by_label("Formula").fill("C10H12N2O")
    ed.get_by_role("button", name="Apply").click()
    ed.get_by_role("button", name="Invented acid").wait_for()
    # not saved yet: the first request to close stays
    pg.keyboard.press("Escape")
    summary(pg, "The changes are not saved")
    # A close warning must not clear the edits or authorize a replacement.
    ed.locator("input[type=file]").set_input_files({"name": "new.msp", "mimeType": "text/plain", "buffer": LIB.encode()})
    pg.locator("#askdlg[open]").wait_for()
    pg.keyboard.press("Escape")
    ed.get_by_role("button", name="Invented acid").wait_for()
    ed.evaluate("""(el, text) => {
        const files = new DataTransfer();
        files.items.add(new File([text], "new.msp"));
        el.dispatchEvent(new DragEvent("drop", {dataTransfer: files, bubbles: true, cancelable: true}));
    }""", LIB)
    pg.locator("#askdlg #askno").click()
    ed.get_by_role("button", name="Invented acid").wait_for()
    ed.get_by_role("button", name="m/z 300.2 RT 5").click()
    ed.get_by_role("button", name="Leave out this record").click()
    summary(pg, "1 left out")
    # The file copy and in-place save both need a nonempty preview.
    minimum = ed.get_by_label("At least this many peaks")
    export = ed.get_by_role("button", name="Save MSP", exact=True)
    minimum.fill("50")
    minimum.press("Tab")
    summary(pg, "0 kept")
    assert export.is_disabled()
    assert ed.get_by_role("button", name="Save My lab").is_disabled()
    minimum.fill("0")
    minimum.press("Tab")
    summary(pg, "1 kept")
    assert export.is_enabled()
    with pg.expect_download() as d:
        export.click()      # «My lab» lives in the browser: this takes it out
    assert d.value.suggested_filename == "My lab copy.msp"
    copy = open(d.value.path(), encoding="utf-8").read()
    assert "Name: Invented acid\n" in copy and "Formula: C10H12N2O\n" in copy and copy.count("Name: ") == 1, copy
    ed.get_by_role("button", name="Save My lab").click()
    summary(pg, "Saved: 1 records.")
    list_ = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.mylab.spectra'))")
    assert len(list_) == 1 and list_[0]["name"] == "Invented acid" and list_[0]["file"] == "run A" and "Formula: C10H12N2O\n" in list_[0]["msp"], list_
    ed.get_by_role("button", name="Close", exact=True).click()
    ed.wait_for(state="detached")
    assert pg.evaluate("LIB.myLab.file().text()") == list_[0]["msp"] + "\n"
    pg.locator("#lib-list").get_by_text("My lab").first.wait_for()


SPECTRA = [{"name": "m/z 177.1022 RT 2", "note": "run A", "file": "run A", "rt": 2, "prec": 177.1022, "pol": 1, "peaks": [[60.51, 100], [70.52, 40]]},
           {"name": "m/z 300.2 RT 5", "note": "run A", "file": "run A", "rt": 5, "prec": 300.2, "pol": 1, "peaks": [[90.5, 100]]}]

with sync_playwright() as pw:
    r = Run(port=free_port(), wd="/tmp/wd_msp_editor")
    try:
        for width, height in ((1440, 900), (820, 1180)):
            pg = r.page(pw, flow_hidden=True, touch=width < 1000, viewport={"width": width, "height": height})
            pg.evaluate("s => localStorage.setItem('mzlab.mylab.spectra', JSON.stringify(s))", SPECTRA)
            pg.evaluate("LIB.open()")
            pg.locator("#lib-edit").click()
            pg.locator("#mspedit[open]").wait_for()
            edit_file(pg)
            edit_my_lab(pg)
            print("OK MSP editor", width)
    finally:
        r.close()
