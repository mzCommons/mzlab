# Attributio golden data on the synthetic campaign

Written by `tools/attributio_reference.py` with Attributio 1.12.0:

    ATTRIBUTIO_SRC=<path of attributio/src> python3 tools/attributio_reference.py [--verify]

One JSON per stage in `sintetica/` (campagna, letture, rilevazione, livelli, identita, proposte, decisioni, sirius, standard, abbinamenti) and one JSON for the sorbent campaign in `sorbenti/` (input `tests/data/attributio/campagna_sorbenti/`). Input: `tests/data/attributio/campagna_sintetica/` (sha256 in `tests/data/attributio/README.md`). A case that does not match is not fixed by changing these files.

| File | sha256 |
|---|---|
| `abbinamenti.json` | `76b17e4119e86eb4bb8d44b8ca92e0887bd52af8f472daa0e7c870c3f1985dda` |
| `campagna.json` | `1ef6b5cd901833371fc1b69c6093b7d72e3cbf558144d9c7a689b220ff767e37` |
| `decisioni.json` | `9dd58a5ffe1e0bb904e8357330d4d57f32fc355d9de5708440cdde2d81669941` |
| `identita.json` | `2ec61d93274e86c5a1a8d353e5e1b69088fe58375b0eac971d35418cfe6fd6f7` |
| `letture.json` | `b0759c7406215ef29018a1e100a9e5980cf7a6ebb8081612079b4f909689b54f` |
| `livelli.json` | `569b3050082163cec9070ed670dfd7f1bfae86188351ae4077408605fb8e9db9` |
| `sirius.json` | `32974ef3a7d585ba40f7d8435b52526a1498c53dd1114b180d83b3128211ebc8` |
| `standard.json` | `dfd3d84e9e5bd2de88b802541d71b4fdd69d624d6f4531186ce41b7da2306123` |
| `proposte.json` | `5a47cd83b538cc5c5ba43704387cf8a21b221a507f74051906638dfcc8de4846` |
| `rilevazione.json` | `bb17ed23002afb4a8eaecf5d3147da61347bd49be2b02426f899683f422ce64e` |
| `sorbenti/sorbenti.json` | `0034ebf388572845ac1f684446fea93a180e65ef25a1a16a25e6cb87bac06a98` |

| `banco/feature_decisions.csv` | `d112f41005358c1d124e4f2e15b6dd16608db9c74cced72971532e3ff4ca3337` |
| `banco/livelli.json` | `fc264ff6f7d884eaa2abf8cf0c91e9705b93af89586316847a15a0334faff958` |
| `esportazione/gradiente.json` | `1fd901d6ee39afbaf8517305d8476201dc6212cbacb146cc1e12713646cb6f30` |
| `esportazione/pubblicazione.json` | `dd00960d791e01f4ab1fafc8620a06af0d4ba8b8c034efc18bc1fc67c5392961` |
| `esportazione/quantificazione.json` | `7acd0c92d330fecc5d5172da9d87735a488f951540d39fd25bac28f8922db1e0` |
| `esportazione/schymanski.json` | `a32363a1f83a0e7e08cca1b9b777e0a29da1af407eb305f0231103854c2337e1` |
