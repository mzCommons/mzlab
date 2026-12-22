# Opening specimens and their names (`leaf-snow.js`, `leaf-names.js`, #5818)

The empty file list shows one seasonal specimen at a time (`leaf-wind.js`, forms in `leaf-guests.js` and `leaf-snow.js`). The specimen that rests carries a name tooltip: the existing program tooltip (`tooltip.js`), armed on the SVG as `data-tip` only while the object rests, 700 ms of rest (`#fl-hint`), cleared by the event `qtip:hide` when the object moves, is replayed or replaced. No timer or pointer listener of its own, no touch-only popup.

## Winter: 20 snow crystals, one Magono and Lee class each
Source: Magono, C. and Lee, C. W. (1966), Meteorological classification of natural snow crystals, J. Fac. Sci. Hokkaido Univ. Ser. VII 2(4), 321-335 (Hokkaido University repository, huscap 8672). Codes and English names are the ones of its Table 1 and plate captions, checked against the paper. The paper spells «skelton»; we do not use that class. The drawings are stylised: they show the diagnostic feature of the class, not a photograph.

| Id | Code | Name |
|---|---|---|
| snow-0 to snow-5 | P1a to P1f | hexagonal plate, sectorlike branches, broad branches, stellar, ordinary dendritic, fernlike |
| snow-6 to snow-9 | P2a to P2d | stellar with plates at ends, stellar with sectorlike ends, dendritic with plates at ends, dendritic with sectorlike ends |
| snow-10 to snow-12 | P2e to P2g | plate with simple, sectorlike, dendritic extensions |
| snow-13, snow-14 | P3a, P3b | broad branch and dendritic crystal with 12 branches |
| snow-15 to snow-19 | C1e, C1f, N1a, CP1a, C1d | solid column, hollow column, elementary needle, column with plates, hollow bullet |

The tooltip reads «name · code». Texts are in `lang/en/leaf-names.js` (English only, like the rest of the program); keys `leaf.snow.<code>`.

## Autumn: 20 leaves of 20 tree species (`leaf-leaves.js`)
One real species per drawing, none repeated (ids `leaf-0` to `leaf-19`, table `LEAVES`: binomial, part drawn, common-name key). The silhouettes are drawn from standard flora descriptions (outline, lobes, margin, base, compound layout), stylised, not traced.

Species: Ginkgo, Norway and Japanese maple, pedunculate and northern red oak, European beech, silver birch, European aspen, sweetgum, London plane, small-leaved lime, field elm, sweet chestnut, white willow, olive, tulip tree, hornbeam, hazel, horse chestnut (compound leaf) and rowan (compound leaf).

The tooltip reads «common name · binomial», e.g. «Rowan compound leaf · Sorbus aucuparia». Names in `lang/en/leaf-names.js`, keys `leaf.tree.<slug>`.

The six old hand-drawn leaves (ginkgo, beech, oak, maple, birch, olive) are no longer in the rotation.

## Spring: 20 flowers of 20 species (`leaf-flowers.js`)
Ids `flower-0` to `flower-19`, table `FLOWERS`. Top views (daisy, dandelion, wood anemone, primrose, violet, lesser celandine, daffodil, wild cherry, cuckooflower, marsh marigold, forsythia, columbine) and side views (crocus, snowdrop, tulip, bluebell, grape hyacinth, lily of the valley, magnolia, white dead-nettle). Names in `lang/en/leaf-names.js`, keys `leaf.flower.<slug>`. The same reference caveat as the leaves applies: binomials checked, see Name check.

## Summer: 20 wind-dispersed fruits and seeds (`leaf-seeds.js`)
Ids `seed-0` to `seed-19`, table `SEEDS`: binomial, part drawn, common-name key. The label names the part honestly: a samara, an achene or a nutlet is a fruit, not a seed. Floaters (seed-0 to seed-7: dandelion, goat's-beard, creeping thistle, rosebay willowherb, white willow, common milkweed, broadleaf cattail, traveller's-joy) drift; winged forms (seed-8 to seed-19: birch, sycamore, field maple, ash, wych elm, hornbeam, lime, Scots pine, Norway spruce, tree of heaven, tulip tree, catalpa) spin like the former samara. Keys `leaf.seed.<slug>`. The old hand-drawn samara left the rotation.

## Name check
Every binomial (60) was matched against the GBIF backbone (species/match, 18 Dec 2026: exact and accepted; Salix alba returned no match twice, so it was confirmed on Wikipedia instead) and the drawn form compared with the flora description. GBIF lists the fireweed as Chamaenerion angustifolium (Epilobium angustifolium is the older name): we use the accepted one. Hybrids are written with ×.

## Landing and pile (`leaf-pile.js`, `leaf-solid.js`)
Every object is solid. Its body is the convex outline of its real lines plus 1.1 px (`points()` reads the path data, `hull()` makes the outline), so two
drawings never overlap and a thin star keeps other objects out of the space between its arms. `settle()` tries 12 random drops: the body goes down until it
touches the floor or another body, then rolls and slides while its centre of mass can still go down. The lowest good place wins. The walls and the top are the
edges of the box, which reaches the border of the panel and the line under its header.

The way down is solid too. `lane()` gives the free space to the left and to the right at each height. The sway, the turn and the push of the pointer stay inside
it, so an object slides along its neighbours and never crosses them. Only an object on the floor has a shadow.

With motion allowed, about 2 s after a landing the next object starts from above the top edge. It is another kind (a drawing comes back only when a wide panel
has used all 20). The landed ones stay as still copies in `#fl-hint > .leaf-pile` (no tooltip, no events). When 5 drawings in a row find no place under the top
edge, the pile fades out in 0.9 s and starts again. It also starts again when the panel becomes narrower than the pile. Only `transform` and `opacity` change,
and the timer runs only while the box is visible and motion is allowed. Reduced motion keeps one still object, its real lowest point on the shadow
(`footprint()`). Tests: `tests/leaf_seasons_node.mjs`, `tests_e2e/e2e_foglia_pila.py`.
