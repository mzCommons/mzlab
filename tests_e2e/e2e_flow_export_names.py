"""Dotted step identifiers must survive Flow export and download."""
# covers: flow/lazy/flow-button-export.js
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]


def check(page):
    page.set_content("<script>window.QTOOLS = {}; window.I18N = {t:(key,p)=>p?.name || key}</script>")
    for part in ("button", "button-export"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-{part}.js")
    page.evaluate("""() => {
        const steps = [
            {id:"labels.one", step:"export.annotations@1"},
            {id:"table.final", step:"export.table_csv@1"}
        ];
        const files = steps.map(s => ({name:s.id + ".csv", text:"id\\n" + s.id}));
        document.body.append(...QTOOLS.guided.saves.files({}, {group:"demo"}, {files}, steps, ""));
    }""")
    buttons = page.locator(".flow-saves button")
    assert buttons.all_text_contents() == ["CSV", "flow.export.names"]
    for index, (name, step) in enumerate([("flow-demo.csv", "table.final"), ("flow-demo-labels.one.csv", "labels.one")]):
        with page.expect_download() as event:
            buttons.nth(index).click()
        download = event.value
        assert download.suggested_filename == name
        assert download.path().read_bytes() == f"id\n{step}".encode()

    # A table step can have the same output name as a formula.classes sidecar.
    for suffix, label in (("samples", "files"), ("features", "features")):
        stem = "table.classes." + suffix
        for step, instance, title, filename in (
            ("export.table_csv@1", stem, "CSV", "flow-demo.csv"),
            ("formula.classes@1", "table", f"flow.export.classes.{label}", f"flow-demo-classes-{label}.csv"),
        ):
            page.evaluate("""([step, id, stem]) => {
                const files = [{name:stem + ".csv", text:"id\\n" + id}];
                document.body.replaceChildren(...QTOOLS.guided.saves.files({}, {group:"demo"}, {files}, [{id, step}], ""));
            }""", [step, instance, stem])
            assert buttons.all_text_contents() == [title], (stem, step, buttons.all_text_contents())
            with page.expect_download() as event:
                buttons.press("Enter")
            assert event.value.suggested_filename == filename
            assert event.value.path().read_bytes() == f"id\n{instance}".encode()


def check_groups(page):
    """Live groups whose names start with the prefixes of the saved names keep their whole name; a reopened package does not get the prefix twice."""
    page.set_content("<script>window.QTOOLS = {}; window.I18N = {t:(key,p)=>p?.name || key}</script>")
    for part in ("button", "button-export"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-{part}.js")
    names = page.evaluate("""() => {
        const named = QTOOLS.guided.saves.named;
        return ["café", "flow-café", "partial-flow-café"].map(g => named(g)).concat([named("flow-café", true), named("partial-flow-café", true), named("café", true)]);
    }""")
    assert names == ["flow-café", "flow-flow-café", "flow-partial-flow-café", "flow-café", "flow-café", "flow-café"], names
    assert len(set(names[:3])) == 3
    page.evaluate("""() => {
        const steps = [{id:"table.final", step:"export.table_csv@1"}];
        for (const group of ["café", "flow-café", "partial-flow-café"])
            document.body.append(...QTOOLS.guided.saves.files({}, {group}, {files:[{name:"table.final.csv", text:"id\\n" + group}], record:{}}, steps, "", async () => new Uint8Array([1])));
    }""")
    saved = []
    buttons = page.locator(".flow-saves li")
    for i in range(buttons.count()):
        row = buttons.nth(i)
        if row.locator("button").first.text_content() == "flow.package.save":
            with page.expect_download() as event:
                row.locator("button").first.click()
            saved.append(event.value.suggested_filename)
    assert saved == ["flow-café.flowpkg", "flow-flow-café.flowpkg", "flow-partial-flow-café.flowpkg"], saved
    csvs = []
    for i in range(page.locator(".flow-saves").count()):
        with page.expect_download() as event:
            page.locator(".flow-saves").nth(i).get_by_role("button", name="CSV").click()
        csvs.append((event.value.suggested_filename, event.value.path().read_bytes()))
    assert [n for n, _ in csvs] == ["flow-café.csv", "flow-flow-café.csv", "flow-partial-flow-café.csv"], csvs
    assert [b for _, b in csvs] == [("id\n" + g).encode() for g in ["café", "flow-café", "partial-flow-café"]]


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser.new_page())
        check_groups(browser.new_page())
