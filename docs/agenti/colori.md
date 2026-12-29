# Colour rules

One colour, one meaning. Read before you add or change a colour in the site or the app.

## Rules
1. **Interface**: use the selected light or dark theme and its CSS variable `--accent` (always six hex digits: `mappa3d.js` reads it as `#rrggbb`). Text on an accent fill uses `--on-accent`, never `#fff`. Keep text, borders, hover and focus legible on both menu surfaces and in system contrast modes.
2. **Files**: one colour everywhere (list, traces, legend, selector), from `PALS.file` in `explore.js`. The palette is checked by `tests/test_palette_file.py` (OKLab distance with protanopia and deuteranopia simulated, line contrast 3:1). Blanks stay grey.
   `placeFiles` (`sfumature.js`) gives one place per physical file: its Full Scan and MS2 parts share the colour. A place stays with its file when others are added or removed and is saved with the session; a new file takes the first free one.
   From the ninth file the eight colours come back as a darker, then a lighter shade (`palAt`), with another line width (`fwidth`): no two of 96 files share both. The list shows the colour in the checkbox (#9549). «By time» is only a choice in the settings, never automatic (#4621).
   Replicates share a colour (`file-tones.js`): when two samples of one kind and polarity have the same time, each time of a series takes one colour. Picking a palette in the settings gives one colour per file again.
3. **Ions, transitions, multiple XICs, UV channels**: the same palette by position, only inside the panel that has a legend; samples differ by dash. With one sample the first ion takes the file colour (`SIMUI.style`).
3b. **Active controls** (pressed tool, side-bar toggle, `.ovb.on`): soft fill `--tint` with `--accent` text and a border of 35 % accent over `--line`, never a solid accent fill; Ketcher takes the same two values (`disegno-tinta.js`). Changing theme or tint leaves `PALS.file`, file assignments and scientific colour scales unchanged.
4. **States**: green `--ok`, amber `--warn`, red `--bad`, always with an icon or a word, never colour alone.
5. **Panel pairs**: no colour; the chain and the number tell them apart.
6. **Polarity labels**: neutral, the sign says it.
7. **Gradient curve** over a chromatogram: grey (`--muted`), dashed, never a data colour (`GRADIENTE.colorOf`).
8. **Unchanged by design**: integrations (trace colour, dashed when manual), identification levels (Okabe-Ito with the level code), RT-m/z maps (viridis, cividis), periodic table and drawing highlights, the six palettes of the settings (only the default changed).
9. **Themes**: the default light theme is «Luce» with the Slate tint (`data-tone=slate`, accent `#2f4b7c`, `--bg` `#f2f5f9`). Every colour has a light and a dark version; high contrast uses black on white (white in the dark theme).
10. **Tints**: six at most, light theme only: Slate, Paper (`#845a0f`), Sage (`#32512c`), Daylight (`#157171`, `:root` with no `data-tone`), Lavender (`#5a5294`), Graphite (`#262b35`).
   The accents stay at least 7.5 apart (OKLab x100) and the dot in Settings is the accent, lightened in the dark theme (`tests/test_tinte_chiare.py`). The tint never changes the file palette.
   A saved Sky (removed) and the settings saved before Slate became the default open as Slate.

## Checks
`python3 -m pytest tests/test_palette_file.py`; many files: `tests_e2e/e2e_file_colors.py`; MRM colours: `tests_e2e/e2e_sim_colore_file.py`.
