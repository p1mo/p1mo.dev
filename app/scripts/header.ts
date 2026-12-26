// Navigation of the header. Two tiles share one row:
//   - the lens stands on the current page and moves only when a link is pressed. It is a coloured copy of the row, seen
//     through a window, so a word is always exactly in one colour or in the other.
//   - the hover tile is quiet, lies under the words and follows the mouse.
//
// Smooth by construction:
//   - only transforms move, so the browser runs the motion on the compositor and a busy page cannot make it stutter.
//     Each edge of a tile is a box that slides (.cut) with a box inside that slides back by the same amount (.hold):
//     the edge moves, what is inside stands still.
//   - nothing moves while one page is exchanged for the next. The lens starts on press, the new page is fetched
//     meanwhile, and the switch happens once the lens has arrived. The next page draws it at rest in the same place.

type Edges = { l: number; r: number; c: number }; // left edge, right edge, middle, in px inside the row

const nav = document.querySelector<HTMLElement>("header nav");
const lens = nav?.querySelector<HTMLElement>(".lens");

const calm = matchMedia("(prefers-reduced-motion: reduce)");

// The opening plays on the first page of a visit and when a page is loaded again, not on the way from page to page.
const [navigation] = performance.getEntriesByType("navigation") as PerformanceNavigationTiming[];
if ("intro" in document.documentElement.dataset || navigation?.type === "reload") document.documentElement.dataset.show = "";

// Both edges leave together and arrive together. In between the side in front is a little ahead, so the tile gives in the
// direction it travels and is back in shape when it stops.
const FRONT = "cubic-bezier(0.3, 0.6, 0.1, 1)";
const BACK = "cubic-bezier(0.42, 0.3, 0.1, 1)";

// a tile whose two edges can be moved on their own
const tile = (root: HTMLElement) => {
  const part = (name: string): HTMLElement | null => root.querySelector<HTMLElement>(name);
  const left = part(".cut-l")!;
  const right = part(".cut-r")!;
  const holdLeft = part(".hold-l");
  const holdRight = part(".hold-r");
  let running: Animation[] = [];

  const shift = (box: HTMLElement): number => new DOMMatrixReadOnly(getComputedStyle(box).transform).m41;

  // where it is right now, also in the middle of a glide
  const now = (): Edges => {
    const l = shift(left);
    const r = -shift(right);
    return { l, r, c: (l + root.getBoundingClientRect().width - r) / 2 };
  };

  const place = ({ l, r }: Edges): void => {
    for (const animation of running) animation.cancel();
    running = [];
    root.style.cssText = `--l:${l}px;--r:${r}px`;
  };

  const glide = (from: Edges, to: Edges, duration: number, delay = 0): void => {
    place(to);
    if (calm.matches) return;
    const way = to.c - from.c;
    const move = (box: HTMLElement | null, a: number, b: number, easing: string): Animation[] =>
      box
        ? [
            box.animate([{ transform: `translateX(${a}px)` }, { transform: `translateX(${b}px)` }], {
              duration,
              easing,
              delay,
              fill: "backwards",
            }),
          ]
        : [];
    const easeLeft = way > 0 ? BACK : FRONT;
    const easeRight = way < 0 ? BACK : FRONT;
    running = [
      ...move(left, from.l, to.l, easeLeft),
      ...move(holdLeft, -from.l, -to.l, easeLeft),
      ...move(right, -from.r, -to.r, easeRight),
      ...move(holdRight, from.r, to.r, easeRight),
    ];
  };

  const moving = (): Animation[] => running.filter((animation) => animation.playState === "running" || animation.pending);

  return { now, place, glide, moving };
};

if (nav && lens) {
  const lensTile = tile(lens);

  // the quiet tile under the mouse
  const hover = document.createElement("div");
  hover.className = "hover";
  hover.setAttribute("aria-hidden", "true");
  hover.innerHTML = '<div class="cut-l"><div class="hold-l"><div class="cut-r"></div></div></div>';
  nav.prepend(hover);
  const hoverTile = tile(hover);

  const links = [...nav.querySelectorAll<HTMLAnchorElement>("a")];

  const clean = (path: string): string => path.replace(/\/$/, "") || "/";
  const linkOf = (path: string): number => links.findIndex((link) => clean(new URL(link.href).pathname) === clean(path));
  const current = (): number => links.findIndex((link) => link.getAttribute("aria-current") === "page");

  let at = links.findIndex((link) => link.hasAttribute("data-at"));
  let moved = false; // the visitor was faster than the opening

  // whole pixels on the screen, otherwise the edge of the lens would be soft
  const edges = (index: number): Edges => {
    const link = links[index]!.getBoundingClientRect();
    const box = lens.getBoundingClientRect();
    const l = Math.round(link.left) - box.left;
    const r = box.right - Math.round(link.right);
    return { l, r, c: (l + box.width - r) / 2 };
  };

  const closed = ({ c }: Edges): Edges => ({ l: c, r: lens.getBoundingClientRect().width - c, c });


  // longer ways take a little longer, but never so long that the visitor waits for the tile
  const time = (steps: number): number => 230 + 30 * Math.min(3, Math.abs(steps));

  const aim = (index: number): void => {
    if (index < 0 || index === at) return;
    moved = true;
    const to = edges(index);
    if (at < 0) {
      nav.dataset.lens = "";
      lensTile.glide(closed(to), to, 260);
    } else lensTile.glide(lensTile.now(), to, time(index - at));
    at = index;
  };

  let over = -1;

  // Coming in, the hover tile is simply there; from link to link it glides. On the current page it slips under the lens.
  const point = (index: number): void => {
    if (index === over || index < 0) return;
    const to = edges(index);
    if (over < 0) hoverTile.place(to);
    else hoverTile.glide(hoverTile.now(), to, 200 + 20 * Math.abs(index - over));
    over = index;
    nav.toggleAttribute("data-over", index !== at);
  };

  const unpoint = (): void => {
    over = -1;
    nav.removeAttribute("data-over");
  };

  // back to the current page, or closed on a page that is not in the navigation
  const rest = (): void => {
    if (leaving) return;
    const home = current();
    if (home >= 0) aim(home);
    else if (at >= 0) {
      lensTile.glide(lensTile.now(), closed(edges(at)), 220);
      at = -1;
    }
  };

  const indexOf = (target: EventTarget | null): number => {
    const link = target instanceof Element ? target.closest("a") : null;
    return link ? links.indexOf(link) : -1;
  };

  let leaving = false;

  nav.addEventListener("pointerover", (event) => {
    if (event.pointerType === "mouse" && !leaving) point(indexOf(event.target));
  });
  nav.addEventListener("pointerleave", unpoint);
  nav.addEventListener("focusin", (event) => {
    if (!leaving && event.target instanceof Element && event.target.matches(":focus-visible")) point(indexOf(event.target));
  });
  nav.addEventListener("focusout", unpoint);

  // the lens leaves on press, before the click; if no click follows it goes back
  nav.addEventListener("pointerdown", (event) => {
    if (leaving || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    aim(indexOf(event.target));
  });
  document.addEventListener("pointerup", () => setTimeout(rest));
  document.addEventListener("pointercancel", rest);

  const select = (index: number): void => {
    links.forEach((link, n) => {
      if (n === index) link.setAttribute("aria-current", "page");
      else link.removeAttribute("aria-current");
    });
  };

  let ticket = 0;

  // every link to one of the pages counts, also the logo or a link in the text
  document.addEventListener("click", (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const link = event.target instanceof Element ? event.target.closest<HTMLAnchorElement>("a[href]") : null;
    if (!link || (link.target && link.target !== "_self") || link.origin !== location.origin) return;
    if (clean(link.pathname) === clean(location.pathname)) return;
    const index = linkOf(link.pathname);
    if (index < 0) return;

    leaving = true;
    aim(index);
    select(index);
    unpoint();
    nav.dataset.loading = "";

    const moving = lensTile.moving();
    if (!moving.length) return; // already there: the browser goes on at once
    event.preventDefault();
    const mine = ++ticket;
    const arrived = Promise.allSettled(moving.map((animation) => animation.finished));
    const limit = new Promise((done) => setTimeout(done, 350));
    void Promise.race([arrived, limit]).then(() => {
      if (mine === ticket) location.assign(link.href);
    });
  });

  window.addEventListener("pagehide", () => {
    try {
      sessionStorage.setItem("at", links[at]?.getAttribute("href") ?? "");
    } catch {
      // private mode: the next page draws the lens on its own link
    }
  });

  // back and forward can bring this page back exactly as it was left, with the click still on it
  window.addEventListener("pageshow", (event) => {
    if (!event.persisted) return;
    leaving = false;
    ticket++;
    delete nav.dataset.loading;
    const home = linkOf(location.pathname);
    select(home);
    if (home < 0) return rest();
    lensTile.place(edges(home));
    at = home;
  });

  // a new window size, or words that get wider: measured again, without motion
  const snap = (): void => {
    nav.style.removeProperty("--snap");
    const { left } = nav.getBoundingClientRect();
    nav.style.setProperty("--snap", `${Math.round(left) - left}px`);
  };

  let first = true;
  const resized = new ResizeObserver(() => {
    if (!first) snap();
    if (!first && at >= 0) {
      lensTile.place(edges(at));
    }
    first = false;
  });
  resized.observe(document.documentElement);
  resized.observe(lens);

  // The first page of a visit opens the lens. After "back" it stands where the last page left it and glides home, once
  // the content has been exchanged.
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      if (at < 0 || moved) return;
      if ("intro" in document.documentElement.dataset) {
        const to = edges(at);
        lensTile.glide(closed(to), to, 520, 250);
      } else if (at !== current()) setTimeout(() => !moved && rest(), 300);
    }),
  );
}