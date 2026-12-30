// @ts-strict
// @ts-noany
"use strict";

// Native radios provide one Tab stop for the table and arrow navigation between matches.
export function matchChoices(/** @type {HTMLElement} */ body, /** @type {(i: number) => void} */ select) {
  const rows = body.querySelectorAll("tr.row");
  for (const row of rows) {
    const cell = row.children[1];
    const choice = document.createElement("input");
    choice.type = "radio";
    choice.name = "lr-match";
    choice.checked = row.classList.contains("sel");
    choice.setAttribute("aria-label", cell.textContent || row.children[0].textContent || "");
    cell.prepend(choice);
    choice.onchange = () => {
      if (!choice.checked) return;
      for (const other of rows) other.classList.toggle("sel", other === row);
      select(Number(row.getAttribute("data-i")));
    };
    row.addEventListener("click", (/** @type {Event} */ event) => {
      if (event.target !== choice) choice.click();
    });
  }
}
