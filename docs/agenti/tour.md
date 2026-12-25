# Guided tour

The tours of the Data and Drawing views and the story of the example files.

- **Guided tour** (`tour.js`, `TOUR`): two-chapter LR tour (Your data, Tools and movements) with spotlight and accessible label, plus the Drawing chapter 3 (`tour-draw.js`) and the HR chapter 4 (`tour-hr.js`, `TOUR.hr()`, test `e2e_tour_hr`); `#uip-tour` starts the one of the open files' world (HR if `BANCO.on()`), invitation at the bottom, as wide as the side panel with equal margins (`TOURDOPO.centra`, non-modal dialog).
- "Not now" or Esc make a bubble appear under the gear (`TOURDOPO.mostra`, `#tour-later`, `aria-live` polite) saying where to redo the tour: it disappears by itself after 10 s, on click or with Esc at the first load and ONCE only per browser (`mzlab.tour.lr`, in memory if localStorage is missing; cleared by "New session"), repeatable from the gear (from Draw the button starts the Draw tour instead, see `drawing.md`).
- The invitation closes by itself after 30 s (`INVITO_MS` in `tour-dopo.js`) like "Not now", bubble included but without moving the focus; the count stops with the pointer over it or with the focus moved inside and resumes from where it was on exit; it resets if the tour starts or the invitation closes (`TOUR.chiudiInvito`); no duration in the text.
- **End of the tour with the example file** (`TOURSCELTA` in `tour-dopo.js`, `TOUR.chiudiEScegli`/`togliEsempio`
  in `tour.js`, `e2e_tour_scelta`): only if the tour itself loaded the example (`caricaEsempio`, which remembers the
  saved NAME in `exampleName`, not the objects: a new load rebuilds `E.files`), "Finish",
  "Skip the tour" and Esc open a modal dialog (`role=dialog`, `aria-modal`, focus on "Keep exploring with
  this file", Tab stays between the two buttons, Esc = keep). "Remove it and start fresh" removes only that file with
  `fileRemoval` (take + free + `reindexAfterFree`, immediately and without Undo): panels, rows, engine session
  and `mzlab.nbpending` no longer name it, the view goes back to `landing`; saved settings do not change. With
  own files already loaded the tour has loaded nothing: no question, no file touched. A reload
  mid-tour leaves the example as a normal file and no overlay (the tour state is only in
  memory). `TOUR.chiudi` also removes `#tour-live`. Page only: no CLI command.
- The "file" step opens the File side panel and closes it again at the end of the step (`prep` returns the function that undoes it); the "bar" step points to `#stbar`; `e2e_tour` checks that every step finds its visible target.
- **The example story** (chapter 5, `tour-story.js`, `TOUR.story()`, test `e2e_tour_story`): «Follow the story» in the example files (`#demostory`). Each step has `ready`/`load`: it opens its `DEMO_SETS` group with `upload` (nothing twice),
  shows only those files (`soloNow`) and changes resolution with `OPENNOW.toWorld`; while files open the bubble is `aria-busy`. It does not start with a file of the student's own in the session. Left half way, Info says «Resume the story» (step in memory); the end asks for all the example files. No value of the data in the texts.
- The bubble tip (`--ta`) is computed in `updatePosition` from the target's rectangle; geometric test: `e2e_tour_ancoraggio` (1280, 1440, 1024).
