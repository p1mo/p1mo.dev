import "../components/icons.ts";

import "./easter-egg.ts";
import "./header.ts";
import "./refs.ts";
import "./langs.ts";
import "./skills.ts";
import "./images.ts";
import "./themes.ts";
import "./stats.ts";



const title = document.querySelector<HTMLElement>(".home-container .heading .info .title");
const first = title?.querySelector<HTMLElement>(".first") ?? null;
const last = title?.querySelector<HTMLElement>(".last") ?? null;

const MIN = 28; // px: smaller than this and the name wraps between first and last name instead
const MAX = 96; // px: a very short name does not grow beyond this
const STROKE = 1.5; // px: the outline of the last name sticks out half of this on each side
const GAP = 22; // px at a font size of 100px: the space between first and last name (0.22em, same as in the CSS)

const context = document.createElement("canvas").getContext("2d");

const fit = (): void => {
  if (!title || !context) return;

  context.font = `100px ${getComputedStyle(title).fontFamily}`;
  // the letters themselves, without side bearings: first name, the gap, last name
  const a = context.measureText((first?.textContent ?? title.textContent ?? "").trim());
  const b = context.measureText((last?.textContent ?? "").trim());
  const ink = last
    ? a.actualBoundingBoxLeft + a.width + GAP + b.actualBoundingBoxRight
    : a.actualBoundingBoxLeft + a.actualBoundingBoxRight;
  const available = title.parentElement?.clientWidth ?? 0; // the column: the h1 itself shrinks to its text
  if (!ink || !available) return;

  // quarter pixels: one pixel of font size is ~7px of width on a 10 letter name, too coarse to line up with the cards
  const wanted = Math.floor(((100 * (available - STROKE)) / ink) * 4) / 4;
  const fits = wanted >= MIN;
  title.toggleAttribute("data-fit", fits); // one line only if it fits at MIN or more
  // a name too long for one line goes back to the CSS size and wraps between first and last name
  if (fits) title.style.setProperty("--name-size", `${Math.min(MAX, wanted)}px`);
  else title.style.removeProperty("--name-size");
};

if (title) {
  fit();
  // Bungee changes the width once it has loaded. Until the name has its final size the column stays hidden (see the
  // CSS), so nothing jumps; then everything fades in one after the other.
  void document.fonts.ready.then(() => {
    fit();
    (title.parentElement ?? title).setAttribute("data-fitted", "");
  });
  new ResizeObserver(fit).observe(title.parentElement ?? title);
}