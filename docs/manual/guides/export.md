# Export and report

Goal: keep what you found in files other people can open.

| What | How | Format |
|---|---|---|
| A plot | "Download" in the panel bar: image, or "Export figure" | PNG, SVG, PDF |
| Plot data | "Download" in the panel bar, data | Excel (.xlsx), CSV |
| Areas and S/N | "Manual integrations" table, "Download xlsx" or "Download CSV" | Excel (.xlsx), CSV |
| Calibration line | Calibration window | Excel (.xlsx) |
| Converted files | "Save converted mzML" on a file, or "Download all the mzML files" | indexed mzML |
| Structures | Drawing view | see [Draw molecules](../tools/draw.md) |
| Feature tables | `mzlab-cli features --out` | CSV |

## For the report

- Write the version of mzLab: the "i" button shows it.
- State the S/N definition, the XIC window and the smoothing, if any (areas are computed on the raw signal).
- [Cite mzLab](../about/cite.md).
- The command line writes the choices it made (`--notes`, `--report`), so a run can be repeated.
