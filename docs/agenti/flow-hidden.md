# Flow in the main menu

- The site and app show the Flow button between Data and Drawing in the main navigation. Its icon uses the text colour. The compact phone viewer has no analysis tabs.
- The button is in `index.html`. `first-paint.js` saves early clicks. `tpmine-loader.js` replays them, registers the tool and reuses the button. The package loads at idle or on demand; the idle load waits while a file is picked or opening.
- `?flow=0` disables the button before paint through `sito.js` and `.sito-noflow`. The loader removes it, skips the package and sets `window.MZLAB_FLOW` to false. `FEATURES.flow` reads this flag. Without a URL override, only an explicit `mzlab.dev.flow=0` in local storage hides the button. The CLI is independent.
- `tests_e2e/e2e_flow_nascosto.py` checks keyboard access with untouched storage, the opt-out, the route and legacy profiles. `e2e_testata_stabile.py` checks header geometry during loading.
