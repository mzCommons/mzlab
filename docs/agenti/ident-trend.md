# The precursor across the open files (Libraries tab)

`mzlab/web/ident-trend.js`, a row under the spectrum line of the Libraries tab. It shows if the ion of the chosen MS2 spectrum is in the other open files, and in which.

- **Question**: `api/rawxic?k=K&mz=M&rt=A,B&da=D` for each file. M is the precursor, D the m/z tolerance of the search in Da, A and B are the RT of the
  spectrum ± 0.25 min. The tooltip states all of them. The same numbers from the CLI: `mzlab-cli raw xic FILE... --mz M --rt A,B --da D --json`
  (`area` and `verdict` of each row).
- **Files**: open files with survey scans in the polarity of the spectrum, in the order of the list. MS2 and MRM entries hold no MS1 trace. With fewer than two there is no row.
- **Values**: `nothing` is an area of zero. `no_data`, or a file that cannot be read, has no value: a cross, an empty cell and a gap in the line, never a zero.
- **Marks**: disc = sample, open square = blank (`SAMPLES_DOC.kindOf`), cross = no value. The sum beside the curve counts only the verdict `peak`. A `trace` keeps its area
  and the data table says so. The data table opens with the button or with T on the chart.
- **Cost**: three files at a time, after 350 ms on the same spectrum. Answers are kept per file and question; a failure is asked again. An answer that
  arrives after another spectrum was chosen is dropped.
- It is information only: no score, level or order depends on it, and there are no statistics on the trend.

Test: `tests_e2e/e2e_ident_trend.py` (`MZLAB_TREND_SHOTS=DIR` saves the screenshots).
