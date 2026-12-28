// Presentation only. Callers supply a fresh parent SVG and localized labels.
// Each group is an alternative. Its equivalent sites are individually selectable,
// never drawn together. Bounds include clearance in the parent's viewBox units.
/** @typedef {{label: string, bounds?: DOMRectReadOnly}} ParentSite */

/**
 * @param {SVGSVGElement} parent
 * @param {string} selectorLabel
 * @param {{label: string, sites: ParentSite[]}[]} [groups]
 */
export function parentRegions(parent, selectorLabel, groups = []) {
  const view = document.createElement("div");
  view.append(parent);
  const sites = groups.flatMap(group => group.sites);
  if (!sites.length) return view;

  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("aria-hidden", "true");
  path.setAttribute("pointer-events", "none");
  path.setAttribute("fill", "none");
  path.setAttribute("stroke", "currentColor");
  path.setAttribute("stroke-width", "2");
  path.setAttribute("stroke-dasharray", "4 3");
  path.setAttribute("vector-effect", "non-scaling-stroke");

  const label = document.createElement("label");
  const select = document.createElement("select");
  select.style.maxWidth = "100%";
  for (const group of groups) {
    if (!group.sites.length) continue;
    const options = document.createElement("optgroup");
    options.label = group.label;
    for (const site of group.sites) options.append(new Option(site.label));
    select.append(options);
  }
  label.append(selectorLabel, select);
  view.append(label);

  function draw() {
    path.remove();
    const box = sites[select.selectedIndex]?.bounds;
    if (!box) return;
    const { x, y, width, height } = box;
    if (![x, y, width, height].every(Number.isFinite) || width <= 0 || height <= 0) return;
    const arm = Math.min(width / 4, height / 3);
    const right = x + width;
    path.setAttribute("d", `M${x + arm} ${y}H${x}v${height}h${arm} M${right - arm} ${y}H${right}v${height}h${-arm}`);
    parent.append(path);
  }
  select.addEventListener("change", draw);
  draw();
  return view;
}
