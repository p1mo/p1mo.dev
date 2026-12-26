// The languages: the bar becomes a mosaic in which every tile stands for the same share of the code. Mosaic, legend
// and the starred repositories next to them are one control: the language under the pointer (or focus) is marked in all three, CSS steps everything else back.
// Without this file a plain bar and the legend still show everything.

const root = document.querySelector<HTMLElement>(".ref-stats .code");
const bar = root?.querySelector<HTMLElement>(".bar");

if (root && bar) {
  const entries = [...root.querySelectorAll<HTMLElement>(".legend li")];
  const shares = [...bar.querySelectorAll<HTMLElement>("i")].map((part, n) => ({
    lang: part.dataset.lang ?? "",
    value: Number(part.style.getPropertyValue("--v")) || 0,
    spare: ["blue", "orange", "green", "yellow", "purple", "red", "teal", "pink", "grey"][n % 9]!, // colour of a language the stylesheet does not know
  }));
  const total = shares.reduce((sum, { value }) => sum + value, 0);

  // ---- mosaic ----

  const GAP = 2;

  /** How many tiles each language gets: at least one, together exactly `count`. */
  const deal = (count: number): number[] => {
    const exact = shares.map(({ value }) => (value / total) * count);
    const tiles = exact.map((share) => Math.max(1, Math.floor(share)));
    let rest = count - tiles.reduce((sum, n) => sum + n, 0);
    const order = exact.map((share, n) => ({ n, part: share - Math.floor(share) })).sort((a, b) => b.part - a.part);
    for (let k = 0; rest > 0; k = (k + 1) % order.length, rest--) tiles[order[k]!.n]!++;
    while (rest < 0) {
      const most = tiles.indexOf(Math.max(...tiles)); // the small ones were rounded up: the largest pays for it
      tiles[most]!--;
      rest++;
    }
    return tiles;
  };

  let columns = 0;
  let widthNow = 0;

  const lay = (first: boolean): void => {
    const width = Math.floor(bar.clientWidth);
    if (!width || width === widthNow || !total) return;
    widthNow = width;
    const pitch = 13;
    const nextColumns = Math.floor((width + GAP) / pitch);
    const rows = width < 700 ? 7 : 5;
    const count = nextColumns * rows;
    if (count < shares.length) return; // more languages than tiles: the bar stays

    // whole pixels over the full width: the first columns are one pixel wider where the width does not divide
    const size = Math.floor((width + GAP) / nextColumns) - GAP;
    const wider = width + GAP - nextColumns * (size + GAP);
    bar.style.gridTemplateColumns = `repeat(${wider}, ${size + 1}px) repeat(${nextColumns - wider}, ${size}px)`.replace(/repeat\(0, [^)]*\) ?/g, "");
    bar.style.gridTemplateRows = `repeat(${rows}, ${size}px)`;
    if (nextColumns === columns) return;
    columns = nextColumns;

    // the same picture every time, also after a resize
    let seed = 7;
    const random = (): number => (seed = (seed * 16807) % 2147483647) / 2147483647;

    const cells = deal(count).flatMap((n, index) => Array<number>(n).fill(index));
    // where two languages meet their tiles mix: neighbours of two columns change places here and there
    for (let at = 0; at < count - rows; at++) {
      const other = at + rows;
      if (cells[at] !== cells[other] && random() < 0.3) [cells[at], cells[other]] = [cells[other]!, cells[at]!];
    }

    const tiles = document.createDocumentFragment();
    cells.forEach((index, at) => {
      const { lang, spare } = shares[index]!;
      const tile = document.createElement("i");
      tile.dataset.lang = lang;
      tile.style.cssText = `--f:var(--icon-${spare});--shade:${[100, 100, 88, 76][Math.floor(random() * 4)]}%;--at:${Math.round(150 + (Math.floor(at / rows) / nextColumns) * 1000 + random() * 220)}`;
      tiles.append(tile);
    });
    bar.replaceChildren(tiles);
    bar.dataset.tiles = "";
    if (first && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
      bar.dataset.lay = "";
      setTimeout(() => delete bar.dataset.lay, 1600);
    }
  };

  lay(true);
  new ResizeObserver(() => lay(false)).observe(bar);

  // ---- what the pointer is on ----

  const now = root.querySelector<HTMLElement>(".now");
  const size = (bytes: number): string => {
    const unit = bytes < 1024 ** 2 ? (["KB", 1024] as const) : bytes < 1024 ** 3 ? (["MB", 1024 ** 2] as const) : (["GB", 1024 ** 3] as const);
    return `${(bytes / unit[1]).toFixed(1).replace(/\.0$/, "")} ${unit[0]}`;
  };
  const quiet = `${shares.length} ${shares.length === 1 ? "language" : "languages"}, ${size(total)}`;
  if (now) now.textContent = quiet;

  let current = "";
  const mark = (lang: string): void => {
    if (lang === current) return;
    current = lang;
    for (const part of root.querySelectorAll<HTMLElement>("[data-lang]")) if (part !== now) part.toggleAttribute("data-active", lang !== "" && part.dataset.lang === lang);
    root.toggleAttribute("data-active", lang !== "");
    if (!now) return;
    const entry = entries.find((item) => item.dataset.lang === lang);
    now.toggleAttribute("data-on", !!entry);
    if (entry) {
      now.dataset.lang = lang;
      now.textContent = `${entry.querySelector(".name")?.textContent} ${entry.querySelector("b")?.textContent}, ${entry.dataset.size}`;
    } else {
      delete now.dataset.lang;
      now.textContent = quiet;
    }
  };

  const langOf = (target: EventTarget | null): string => (target instanceof Element ? (target.closest<HTMLElement>(".bar [data-lang], .legend [data-lang], .star-list [data-lang]")?.dataset.lang ?? "") : "");

  root.addEventListener("pointerover", (event) => {
    // in the gap between two tiles the mark stays, otherwise it would flicker
    if (event.target !== bar) mark(langOf(event.target));
  });
  root.addEventListener("pointerleave", () => mark(""));
  root.addEventListener("focusin", (event) => mark(langOf(event.target)));
  root.addEventListener("focusout", () => mark(""));
}
