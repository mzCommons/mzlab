# The Preview box of the Flow settings

Before Start the page shows how the parent goes along the time (the total signal of each file when there is no parent curve) and the signals that are new or gone between two times. It reads the indexes of the files and
the sample table only: nothing is run, nothing is written, Start never waits for it. Issue FLOW-PREVIEW-CHANGES (#9454). The page that owns the box calls `QTOOLS.guided.preview(body, { files, request, doc, plans })`
after each check of the plan (`flow-button-degradation.js`, with the three drawings at its top); a newer call cancels the older one, and each piece is drawn when its answer arrives.

## The engine (`flowpreview/1`)
One module, `mzlab_core::flowpreview`, for the site (`api/flowpreview`, `Engine.flow_preview`), the app (op `flowpreview`) and the CLI (`mzlab-cli flow preview KIND FILE...`). Four questions, all numbers:
- `signal`: the sum of the intensities of the MS1 scans of each file.
- `parent`: with `mz` and `ppm` (default 5), the highest point of the trace in the strongest file is the time of the parent (`rt`); each file gives its highest point within `win` (0.3) minutes of it. The page takes the first file in time order that has at least 10 % of the strongest height as time zero of the plot (a series may start before the drug is added).
- `changes`: two files, the second the reference.
  A file is sparse cells of 0.05 min × 5 ppm (unit resolution: 1 Da, `[n - 0.2; n + 0.8)`), each the maximum of its peaks.
  The reference is widened by ±0.10 min and ±5 ppm (unit resolution: no m/z widening).
  `scale` is the median ratio of the cells that are strong in both (above 20 times the floor of each file; at least 200 of them, else 1; kept in 0.25 to 4), never a ratio of total signals.
  The floor is the median of the non-zero cells; both directions use the higher of the two floors.
  A cell is new when it is at least 10 times the floor and 10 times the widened reference; gone is the same the other way.
  A change is a connected group (8 neighbours) of at least 4 cells that spans at least 3 RT cells.
  The answer has the counts and the tallest 300 of each sign with `rt`, `mz`, `height`.
- `group`: three or more replicates. For each file the median number of changes against the others, and `odd` when it is at least 20 and 5 times the median among the others.

The thresholds come from the study in the private repository (thresholds written before the numbers). Not validated: unit resolution (the ratio 10 is too strict there on profile baselines, a lower one was only tried on one series), a series whose first file lacks the parent for another reason than the drug being added later.

## The page
Two panels in one grid that follows the width of the box (container query). On the left the parent peak height (with a molecule that some file holds); without it, the total signal per file (rows for up to 10 files, bars side by side above that, a replicate of a time next to the others). The two are never shown together: the bars would say again what the curve says. A replicate that differs is named under the left panel.

On the right the map of new (circle) and gone (diamond) signals with the choice of the pair of times (the time with most new signals first, until the user chooses). One colour for each time. The tooltip of the map says minutes and m/z; the arrow keys read the points. There is no text of caution: the box has only its title.
Tests: `tests/test_flow_preview.py` (the engine through the CLI), `tests_e2e/e2e_flow_preview.py` (the box on a page).
