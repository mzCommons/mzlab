# Library search: the floor of the scores

An identity hit is listed only when it shares a peak with the query and its best score is at least 0.1 (`mzlab_lib::search::MIN_SCORE`, `Hit::is_weak`). The best score is the highest of the entropy, the entropy
without the weak unmatched query peaks (`entropy_denoised`) and the cosine. Under it only the precursor mass agrees.

- **Where**: one rule in the engine, the same in site, app, CLI and MCP. `match_query` (Libraries tab, spectrum header, `spectrum match`) leaves them out in `identity_hits`. The `.wasm` calls `identity` (the
  «Identification» window, the feature table comparison) and `best` («Identify all the MS2») use it too; `identity` returns their number in `weak`.
- **Nothing left**: the window and the tab say «No valid match». The tooltip of the Candidates tab gives the number of hits left out.
- **See them all**: `spectrum match --set min_shared=0`.
- **Not touched**: the analog mode (modified cosine, at least 4 peaks), the EI search, the Flow steps (their own `min_score`, default 0.6) and the levels. No level can start from such a hit: L2a needs an entropy of 0.75.

## Measure (26 Dec 2026)

17,290 positive spectra of MassBank EU (Q Exactive type instruments), each searched in all the others at 10 ppm and 0.01 Da. The right compound has the same first InChIKey block. «Lost» = right compounds with every spectrum
under the threshold; «hidden» = wrong compounds under it.

| Query | Library spectra of the right compound | lost at 0.05 | lost at 0.1 | lost at 0.2 | lost at 0.3 | hidden at 0.1 | hidden at 0.2 |
|---|---|---|---|---|---|---|---|
| as measured | any other (15,538) | 0.00 % | 0.03 % | 0.11 % | 0.26 % | 18 % | 35 % |
| as measured | another laboratory (6,029) | 0.30 % | 1.14 % | 3.20 % | 5.57 % | 25 % | 46 % |
| 30 random peaks of 1-10 % added | any other (15,561) | 0.82 % | 1.87 % | 4.25 % | 6.61 % | 25 % | 44 % |
| 30 random peaks of 1-10 % added | another laboratory (6,033) | 1.03 % | 3.02 % | 7.46 % | 12.20 % | 33 % | 54 % |
| one other spectrum added at equal height | any other (15,594) | 0.38 % | 1.19 % | 3.18 % | 5.89 % | 27 % | 48 % |
| one other spectrum added at equal height | another laboratory (6,055) | 1.16 % | 3.34 % | 8.14 % | 14.14 % | 35 % | 59 % |
| three added | any other (15,704) | 1.15 % | 3.05 % | 7.54 % | 15.52 % | 34 % | 59 % |
| three added | another laboratory (6,102) | 2.62 % | 6.34 % | 14.95 % | 28.81 % | 42 % | 68 % |
| six added | any other (15,766) | 1.26 % | 3.95 % | 11.28 % | 33.43 % | 36 % | 62 % |
| six added | another laboratory (6,142) | 3.78 % | 8.82 % | 22.68 % | 51.32 % | 44 % | 72 % |

- Of the best scores under 0.1 against another laboratory, 8 % belong to the right compound (69 of 891), with one shared peak as the median. From 0.1 to 0.2 it is 15 %, and the loss is about three times larger: 0.1 was chosen.
- The 23,569 right spectra that pass the «few peaks» rule of L3a have a best score of 0.31 or more: none is near the floor.
- Mixed spectra lose more, so a DIA search loses more right compounds than a clean DDA scan. The same floor holds there: the wrong hits hidden grow too.
