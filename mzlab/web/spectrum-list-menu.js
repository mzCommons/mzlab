function command(root, label, control) {
  const row = document.createElement("div");
  row.textContent = label;
  row.tabIndex = -1;
  row.setAttribute("role", "menuitem");
  if (control.title) row.title = control.title;
  if (control.type === "checkbox") {
    row.setAttribute("role", "menuitemcheckbox");
    row.setAttribute("aria-checked", String(control.checked));
    if (control.checked) {
      const check = document.createElement("span");
      check.className = "ck";
      check.textContent = "✓";
      check.setAttribute("aria-hidden", "true");
      row.append(check);
    }
  }
  if (control.disabled) {
    row.className = "dim";
    row.setAttribute("aria-disabled", "true");
  } else row.onclick = () => {
    root.hidden = true;
    control.click();
    AZIONI.menuBack(root);
  };
  return row;
}

function navigate(e, root, input, list, filter) {
  if (e.target.closest(".ctxsub")) return;
  // Keep candidate navigation and cancellation out of both menu handlers.
  if (e.target === input && e.isComposing) {
    e.stopPropagation();
    return;
  }
  const visible = [...list.querySelectorAll('div[role^="menuitem"][tabindex]')].filter(x => !x.closest(".ctxsub"));
  const first = visible[0], last = visible.at(-1);
  if (e.key === "Tab") {
    root.hidden = true;
    AZIONI.menuBack(root);
    return;
  }
  if (e.key === "Escape" && input.value) {
    input.value = "";
    filter();
    input.focus();
  } else if (e.target === input && e.key !== "Escape") {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") (e.key === "ArrowDown" ? first : last)?.focus();
    else if (e.key === "Enter") first?.click();
    else { e.stopPropagation(); return; }
  } else if (e.key === "ArrowUp" && e.target === first || e.key === "ArrowDown" && e.target === last) input.focus();
  else if (e.key === "Home" || e.key === "End") (e.key === "Home" ? first : last)?.focus();
  else return;
  e.preventDefault();
  e.stopPropagation();
}

// Keep the panel renderer, its disabled reasons, shortcuts and submenu handlers.
// Only the command nodes move when filtering. Never reorder or hide data rows.
export function listMenu(ev, items, {cols, headers}, copies, t) {
  const root = document.getElementById("ctx");
  if (!root) return;
  const opener = document.activeElement;
  menu(ev, items);
  const panel = [...root.children].filter(row => row.tagName !== "HR");
  const actions = panel.filter(row => ["panel.dl", "panel.tabp"].includes(row.getAttribute("data-azione") ?? ""));
  const view = panel.filter(row => !actions.includes(row));
  for (const label of cols.querySelectorAll("label")) {
    view.push(command(root, label.textContent, label.querySelector("input")));
  }
  for (const col of headers.querySelectorAll("th:not([hidden]) button")) {
    view.push(command(root, t("sortBy", {column:col.textContent}), col));
  }
  actions.push(...copies.map(b => command(root, b.textContent, b)));
  const head = document.createElement("header");
  head.className = "menu-title";
  const icon = document.createElement("span");
  icon.setAttribute("aria-hidden", "true");
  icon.innerHTML = AZIONI_ICONE.svg("list");
  const input = document.createElement("input");
  input.type = "search";
  input.style.minWidth = "0";
  input.placeholder = t("search");
  input.setAttribute("aria-label", input.placeholder);
  head.append(icon, input);
  head.addEventListener("click", e => e.stopPropagation()); // Keep the document close handler outside the search field.
  const list = document.createElement("section");
  list.setAttribute("role", "menu");
  list.setAttribute("aria-label", t("commands"));
  // The shared submenu placement detects scrolling on #ctx itself.
  head.style.cssText = "position:sticky;top:0;background:var(--panel);z-index:1";
  const empty = document.createElement("p");
  empty.setAttribute("role", "status");
  root.setAttribute("role", "dialog");
  root.setAttribute("aria-label", t("commands"));
  const reset = new MutationObserver(() => {
    if (head.parentNode === root && !root.hidden) return;
    reset.disconnect();
    if (root.querySelector(":scope > header.menu-title") && !root.hidden) return;
    window.CLOSABLE?.remove(root);
    if (root.getAttribute("aria-label") === t("commands")) root.removeAttribute("aria-label");
  });
  reset.observe(root, {childList:true, attributes:true, attributeFilter:["hidden"]});
  root.replaceChildren(head, list, empty);
  window.CLOSABLE?.add(root, () => {
    root.hidden = true;
    AZIONI.menuBack(root);
  }, opener, {x:false});

  const filter = () => {
    const q = input.value.trim().toLocaleLowerCase();
    list.replaceChildren();
    function group(name, entries) {
      const matches = entries.filter(row => [row.textContent, ...[row, ...row.querySelectorAll("[aria-label]")].map(el => el.getAttribute("aria-label")), row.title]
        .some(text => text && text.toLocaleLowerCase().includes(q)));
      if (!matches.length) return;
      const section = document.createElement("section");
      section.setAttribute("role", "group");
      section.setAttribute("aria-label", name);
      const title = document.createElement("span");
      title.className = "ctx-heading";
      title.textContent = name;
      section.append(title, ...matches);
      list.append(section);
    }
    group(t("view"), view);
    group(t("actions"), actions);
    empty.hidden = !!list.childElementCount;
    empty.textContent = empty.hidden ? "" : t("empty");
    root.scrollTop = 0;
  };
  input.oninput = filter;
  head.onkeydown = list.onkeydown = e => navigate(e, root, input, list, filter);
  filter();
  PLACE.at(root, ev.clientX, ev.clientY, ev.clientY);
  root.style.maxHeight = "min(calc(100dvh - 24px), 36em)";
  root.style.overflowY = "auto";
  input.focus({preventScroll:true});
}
