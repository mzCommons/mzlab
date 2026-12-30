"""Compare the filtered CSV download with an independent projection of CLI scan data."""
import csv
import subprocess

from lib import ROOT


def check_csv(page, spec, snapshot, cli):
    # The CLI exports the whole scan in acquisition precision. The panel adds
    # a relative column, selects the strongest peaks and formats for display.
    _, level, index, zoom, *_ = snapshot
    assert level == 1 and zoom is None and index is not None, snapshot[:4]
    file = ROOT / "mzlab/web/esempi/FullScan-0min.mzML"
    output = subprocess.check_output([*cli, "spectrum", "get", str(file),
                                   "--scan", str(index + 1), "--format", "csv"], cwd=ROOT)
    rows = csv.DictReader(output.decode().splitlines())
    peaks = [(float(r["mz"]), float(r["intensity"])) for r in rows]
    top = max(y for _, y in peaks)
    selected = sorted(((m, y) for m, y in peaks if y / top * 100 >= 2), key=lambda pair: -pair[1])[:10]
    assert len(selected) == 10 < len(peaks)
    expected = ["m/z,Intensity,Relative intensity (%)"]
    for mz, y in sorted(selected):
        expected.append(f"{mz:.2f},{y:.5E},{y / top * 100:.1f}")

    old = page.evaluate(f"""() => {{
        const p = {spec}, saved = TABPICCHI.filters(p._tp);
        Object.assign(p._tp, {{sort:"mz", thr:2, max:10, lab:false}});
        p._spectrumList.sync();
        return saved;
    }}""")

    def download_rows():
        with page.expect_download() as download:
            assert page.evaluate(f"TABPICCHI.save({spec})")
        data = download.value.path().read_bytes().decode("utf-8-sig").splitlines(keepends=True)
        if data and data[-1].startswith(('"# mzLab ', '# mzLab ')):
            data.pop()
        return "".join(data).encode()

    try:
        assert download_rows() == ("\n".join(expected) + "\n").encode()
        first = page.locator(".sl-list:visible thead th").first
        first.get_by_role("button").click()
        assert first.get_attribute("aria-sort") == "descending"
        descending = [expected[0], *reversed(expected[1:])]
        assert download_rows() == ("\n".join(descending) + "\n").encode()
        first.get_by_role("button").click()
        assert first.get_attribute("aria-sort") == "ascending"
        assert download_rows() == ("\n".join(expected) + "\n").encode()
    finally:
        page.evaluate(f"""saved => {{
            const p = {spec};
            Object.assign(p._tp, saved);
            p._spectrumList.sync();
        }}""", old)
