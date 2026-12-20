// Server stats popup in the footer: the button opens it (popovertarget), this file places it next to the button,
// makes it grow out of the button and sets the fill of the load meters.

const toggle = document.querySelector<HTMLButtonElement>(".stats-toggle");
const pop = document.querySelector<HTMLElement>(".stats-pop");

if (toggle && pop) {
  const GAP = 26; // px between button and popup
  const EDGE = 12; // px to the window edge

  // "12.40%" -> 0.124, for the rows that carry a percentage
  for (const row of pop.querySelectorAll<HTMLElement>("[data-pct]")) {
    const value = Number.parseFloat(row.dataset.pct ?? "");
    row.style.setProperty("--p", Number.isFinite(value) ? String(Math.min(Math.max(value / 100, 0), 1)) : "0");
  }

  const place = (): void => {
    const button = toggle.getBoundingClientRect();
    // layout size: the closed popup is scaled down, getBoundingClientRect would report that
    const box = { width: pop.offsetWidth, height: pop.offsetHeight };
    const left = Math.min(Math.max(EDGE, button.left + button.width / 2 - box.width / 2), window.innerWidth - box.width - EDGE);
    // above the button, below it when there is no room
    const above = button.top - box.height - GAP >= EDGE;
    const top = above ? button.top - box.height - GAP : button.bottom + GAP;
    pop.style.left = `${Math.round(left)}px`;
    pop.style.top = `${Math.round(top)}px`;
    // it opens as a circle that grows out of the middle of the button: the point inside the popup and a radius that
    // reaches the farthest corner
    const cx = button.left + button.width / 2 - left;
    const cy = button.top + button.height / 2 - top;
    pop.style.setProperty("--cx", `${Math.round(cx)}px`);
    pop.style.setProperty("--cy", `${Math.round(cy)}px`);
    pop.style.setProperty("--r", `${Math.ceil(Math.hypot(Math.max(cx, box.width - cx), Math.max(cy, box.height - cy))) + 2}px`);
    pop.style.setProperty("--dy", above ? "14px" : "-14px");
  };

  // The click comes before the popup opens. A closed popup has no size, so it is shown invisibly for a moment to
  // measure it; it is placed before the first frame and never jumps.
  toggle.addEventListener("click", () => {
    if (pop.matches(":popover-open")) return;
    pop.style.cssText += "display:block;visibility:hidden;";
    place();
    pop.style.removeProperty("display");
    pop.style.removeProperty("visibility");
  });
  pop.addEventListener("toggle", (event) => {
    toggle.setAttribute("aria-expanded", String((event as ToggleEvent).newState === "open"));
  });
  window.addEventListener("resize", () => pop.matches(":popover-open") && place());
  window.addEventListener("scroll", () => pop.matches(":popover-open") && pop.hidePopover(), { passive: true });
}
