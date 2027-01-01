# Export and report

Goal: keep what you found in files other people can open.

| What | How | Format |
|---|---|---|
| A plot | "Download" in the panel header: image, or "Export figure" | PNG, SVG, PowerPoint |
| Plot data | "Download" in the panel header, data | Excel (.xlsx), CSV |
| Areas and S/N | "Integrations" table, the xlsx button or "Download CSV" | Excel (.xlsx), CSV |
| Calibration line | Calibration window | Excel (.xlsx) |
| Converted files | "Save converted mzML" on a file, or "Download all the mzML files" | indexed mzML |
| Structures | Drawing view | see [Draw molecules](../tools/draw.md) |
| Feature tables | `mzlab-cli features --out` | CSV |

## A plot on a slide

"Export figure" with the format "PowerPoint" saves one slide with the plot drawn as shapes. Click a line to change its colour or width, click a label to correct its text. The plot is one group: copy it into your own slides. SVG and PowerPoint are there for a TIC or BPC (up to eight files, without integrations or notes) and for the lines of a mass spectrum. The other plots are saved as PNG.

## For the report

- Write the version of mzLab: the "i" button shows it.
- State the S/N definition, the XIC window and the smoothing, if any (areas are computed on the raw signal).
- [Cite mzLab](../about/cite.md).
- The command line writes the choices it made (`--notes`, `--report`), so a run can be repeated.
