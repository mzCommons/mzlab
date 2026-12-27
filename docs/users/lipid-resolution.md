# Lipid hypotheses in Flow

A library match can have a high score and still leave the chain order unknown.
For example, `PC 16:0_18:1` and `PC 16:0/18:1` compete in the confidence
margin. Lipid hits with different full InChIKeys also compete, even when
their connectivity blocks match. Repeated entries with the same label and
key contribute separate records without becoming competitors.

## Reading an annotation

In `annot/1`, inspect `lipid_evidence` for the original library records.
The confidence level describes the match. The optional `name` and
`lipid_resolution` give the most specific shorthand supported in common.
When no class is supported, the row retains its evidence without assigning
a lipid name. A complete structure in a library entry supplies no independent
structural evidence by itself.

Each `candidates/1` lipid hit can carry a `lipid_support` object. For example,
this synthetic record supports a class and sum composition.

```json
{
  "name": "PC 16:0/18:1",
  "lipid_support": {
    "class": {"label": "PC", "reference": "headgroup-control"},
    "sum": {"label": "PC 34:1", "reference": "composition-control"}
  }
}
```

The reporting order is `class`, `sum`, `chains`, `sn`, `positions`,
`geometry`, `configuration`. Supply a label and a nonempty evidence reference
at each supported step. Missing, incompatible or conflicting assertions stop
the summary at the previous step. The reporter checks the shorthand and
agreement. It does not validate the underlying experiment or generate
fragment evidence. The initial composition checks cover simple numeric
chains. Modified chains can retain a class assignment and the full source
label in evidence.

## mzTab-M

The SML row carries the supported label without borrowing a structure,
formula or identifier from one alternative. SME rows retain the original
labels, structures, spectral references and full keys in
`opt_global_mzlab_inchikey` when the source spectra are available. Reimport
keeps repeated lipid evidence rows separate. Keep the Flow document for the
individual support references and confidence gates.
