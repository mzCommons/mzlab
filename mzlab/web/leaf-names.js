// @ts-nocheck
// Name tooltip of the landing specimen: snow crystals carry their Magono and Lee class (leaf-snow.js), leaves, flowers and fruits their species (leaf-leaves.js, leaf-flowers.js, leaf-seeds.js).
// The label is armed only while the object rests and is removed when it moves, so a pending or visible tooltip never follows a flying object.
import { SNOW } from "./leaf-snow.js";
import { LEAVES } from "./leaf-leaves.js";
import { FLOWERS } from "./leaf-flowers.js";
import { SEEDS } from "./leaf-seeds.js";

// Literal keys, so the catalog check sees every name in use.
const KEY = {
  P1a: "leaf.snow.P1a",
  P1b: "leaf.snow.P1b",
  P1c: "leaf.snow.P1c",
  P1d: "leaf.snow.P1d",
  P1e: "leaf.snow.P1e",
  P1f: "leaf.snow.P1f",
  P2a: "leaf.snow.P2a",
  P2b: "leaf.snow.P2b",
  P2c: "leaf.snow.P2c",
  P2d: "leaf.snow.P2d",
  P2e: "leaf.snow.P2e",
  P2f: "leaf.snow.P2f",
  P2g: "leaf.snow.P2g",
  P3a: "leaf.snow.P3a",
  P3b: "leaf.snow.P3b",
  C1e: "leaf.snow.C1e",
  C1f: "leaf.snow.C1f",
  N1a: "leaf.snow.N1a",
  CP1a: "leaf.snow.CP1a",
  C1d: "leaf.snow.C1d",
};
const FLOWER = {
  commonDaisy: "leaf.flower.commonDaisy",
  dandelion: "leaf.flower.dandelion",
  woodAnemone: "leaf.flower.woodAnemone",
  primrose: "leaf.flower.primrose",
  sweetViolet: "leaf.flower.sweetViolet",
  lesserCelandine: "leaf.flower.lesserCelandine",
  springCrocus: "leaf.flower.springCrocus",
  snowdrop: "leaf.flower.snowdrop",
  wildDaffodil: "leaf.flower.wildDaffodil",
  woodlandTulip: "leaf.flower.woodlandTulip",
  bluebell: "leaf.flower.bluebell",
  grapeHyacinth: "leaf.flower.grapeHyacinth",
  lilyOfTheValley: "leaf.flower.lilyOfTheValley",
  wildCherry: "leaf.flower.wildCherry",
  ladysSmock: "leaf.flower.ladysSmock",
  marshMarigold: "leaf.flower.marshMarigold",
  saucerMagnolia: "leaf.flower.saucerMagnolia",
  forsythia: "leaf.flower.forsythia",
  whiteDeadNettle: "leaf.flower.whiteDeadNettle",
  columbine: "leaf.flower.columbine",
};
const SEED = {
  dandelion: "leaf.seed.dandelion",
  goatsBeard: "leaf.seed.goatsBeard",
  creepingThistle: "leaf.seed.creepingThistle",
  fireweed: "leaf.seed.fireweed",
  whiteWillow: "leaf.seed.whiteWillow",
  commonMilkweed: "leaf.seed.commonMilkweed",
  broadleafCattail: "leaf.seed.broadleafCattail",
  travellersJoy: "leaf.seed.travellersJoy",
  silverBirch: "leaf.seed.silverBirch",
  sycamore: "leaf.seed.sycamore",
  fieldMaple: "leaf.seed.fieldMaple",
  commonAsh: "leaf.seed.commonAsh",
  wychElm: "leaf.seed.wychElm",
  hornbeam: "leaf.seed.hornbeam",
  smallLeavedLime: "leaf.seed.smallLeavedLime",
  scotsPine: "leaf.seed.scotsPine",
  norwaySpruce: "leaf.seed.norwaySpruce",
  treeOfHeaven: "leaf.seed.treeOfHeaven",
  tuliptree: "leaf.seed.tuliptree",
  northernCatalpa: "leaf.seed.northernCatalpa",
};
const TREE = {
  ginkgo: "leaf.tree.ginkgo",
  norwayMaple: "leaf.tree.norwayMaple",
  japaneseMaple: "leaf.tree.japaneseMaple",
  pedunculateOak: "leaf.tree.pedunculateOak",
  northernRedOak: "leaf.tree.northernRedOak",
  europeanBeech: "leaf.tree.europeanBeech",
  silverBirch: "leaf.tree.silverBirch",
  aspen: "leaf.tree.aspen",
  sweetgum: "leaf.tree.sweetgum",
  londonPlane: "leaf.tree.londonPlane",
  smallLeavedLime: "leaf.tree.smallLeavedLime",
  fieldElm: "leaf.tree.fieldElm",
  sweetChestnut: "leaf.tree.sweetChestnut",
  whiteWillow: "leaf.tree.whiteWillow",
  olive: "leaf.tree.olive",
  tulipTree: "leaf.tree.tulipTree",
  hornbeam: "leaf.tree.hornbeam",
  hazel: "leaf.tree.hazel",
  horseChestnut: "leaf.tree.horseChestnut",
  rowan: "leaf.tree.rowan",
};

/** @param {string} id specimen id, e.g. "snow-4" @returns {string} the tooltip text, empty where the specimen has none */
export function nameOf(id) {
  if (id.startsWith("snow-")) {
    const code = SNOW[Number(id.slice(5))];
    return code ? window.I18N.t(KEY[code]) + " · " + code : "";
  }
  if (id.startsWith("flower-")) {
    const f = FLOWERS[Number(id.slice(7))];
    return f ? window.I18N.t(FLOWER[f[2]]) + " · " + f[0] : "";
  }
  if (id.startsWith("seed-")) {
    const f = SEEDS[Number(id.slice(5))];
    return f ? window.I18N.t(SEED[f[2]]) + " · " + f[0] : "";
  }
  if (id.startsWith("leaf-")) {
    const t = LEAVES[Number(id.slice(5))];
    return t ? window.I18N.t(TREE[t[2]]) + " · " + t[0] : "";
  }
  return "";
}

/** @param {SVGSVGElement | null} svg @param {string} id */
export function tipSet(svg, id) {
  if (!svg) return;
  const text = nameOf(id);
  if (text) svg.dataset.tip = text; else delete svg.dataset.tip;
  // a pointer that arrived while the object still moved found no name: it starts its wait now that the name is armed (tooltip.js)
  if (text && svg.matches(":hover")) document.dispatchEvent(new CustomEvent("qtip:arm", { detail: svg }));
}

/** @param {SVGSVGElement | null} svg */
export function tipClear(svg) {
  if (!svg || !("tip" in svg.dataset)) return;
  delete svg.dataset.tip;
  document.dispatchEvent(new CustomEvent("qtip:hide"));
}
