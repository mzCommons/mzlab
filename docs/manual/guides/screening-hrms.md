# High-resolution screening

Goal: find the compounds that appear, grow or disappear along a series of high-resolution files (for example a compound degraded over time).

1. Convert if needed. Centroided data are the right input. Instrument files can be converted by mzLab itself ([Convert to mzML](../files/convert.md)); for MSConvert settings see [High-resolution files](../hr/files.md).
2. Load the series. Drop the files in time order. Large files stay on disk and are read in blocks.
3. Map the run. "+ RT-m/z map" shows every ion over time as spots; the map can subtract one file from another, for example time zero, so that what changed stands out ([RT-m/z map](../data/map.md)).
4. Pick the candidates. Right click a spot of the map and choose to extract its XIC. A peak that grows then falls over the series is a product candidate.
5. Name it. Open the spectrum, select the arrow beside **Formulas** and choose **Elemental composition**. Compare the mass error and evidence for each candidate. Hover a peak to see whether it matches a [known contaminant](../tools/contaminants.md).
6. Use the fragments. With MS² scans, "MS² search" looks for the spectrum in MSP, MGF, JSON or MassBank libraries ([Spectral libraries](../hr/libraries.md)).
7. Tabulate the whole series. The feature table button of the map builds a table of all features across the open files ([Feature table](../data/map.md#feature-table)). The command line does the same from a script:

```
mzlab-cli features t0.mzML t5.mzML t15.mzML t30.mzML --out features.csv --notes notes.json
```

The table has one row per feature, aligned across files; `notes.json` lists every automatic choice with its reason ([Feature tables](../cli/features.md)).
