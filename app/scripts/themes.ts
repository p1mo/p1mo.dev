export const THEME_BOOT_SCRIPT = `(function(){try{var t=localStorage.getItem("theme");if(t!=="light"&&t!=="dark"){t=matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"}var r=document.documentElement;r.dataset.theme=t;r.style.colorScheme=t;var m=document.querySelector('meta[name="theme-color"]');if(m)m.setAttribute("content",t==="dark"?"#10141b":"#f4efe6")}catch(e){}})();`;

export type Theme = "light" | "dark";

export type Reveal = "tiles";

export type Direction = "right" | "left" | "down" | "up" | "diagonal";

const DIRECTIONS: readonly Direction[] = ["right", "left", "down", "up", "diagonal"];

const STORAGE_KEY = "theme";

// Tiles: a grid of squares that grow until they cover the screen. The squares are one clip-path, `path()`, with
// STEPS + 1 keyframes of identical structure, so the browser interpolates every corner smoothly and edges stay
// anti-aliased at any pixel ratio. Nothing is rasterised, cached or decoded.
const CELL = 36; // target tile size in CSS px on a desktop; the grid is width / round(width / CELL) columns
const CELL_MOBILE = 20; // on a narrow screen the tiles are always smaller, so the wave is still visible
const MOBILE_WIDTH = 768; // px; below this the mobile tile size is used
const STEPS = 14; // keyframes between "nothing" and "everything"
const MAX_TILES = 1100; // a very tall window must not turn into thousands of squares
const TILE_GROW = 0.3; // share of the animation one tile needs to grow from nothing to full size
const TILE_SWEEP = 0.55; // share of the animation the sweep across the screen takes
const TILE_JITTER = 0.15; // share a tile may start late, so the wave is not a straight line
const SAFETY_MS = 4000; // a transition that is still running after this is skipped, never cut off mid-way

const REVEAL_MS = 820;

const ORIGINS: readonly (readonly [number, number])[] = [
  [0, 0], [0.5, 0], [1, 0],
  [0, 0.5], [1, 0.5],
  [0, 1], [0.5, 1], [1, 1],
];

let lastOrigin = -1;
let switching = false;
let token = 0;
let styleEl: HTMLStyleElement | null = null;
let liveAnims: Animation[] = [];

const clipStyle = (): HTMLStyleElement => {
  if (styleEl?.isConnected) return styleEl;
  styleEl = document.createElement("style");
  styleEl.dataset.themeRaster = "";
  document.head.append(styleEl);
  return styleEl;
};

// While a switch runs the page must not fade its own colours (the reveal would show a half-faded theme), and the
// two snapshots are stacked normally: the browser default adds them, which brightens every partly covered pixel.
const BASE_RULE =
  ":root[data-vt] *,:root[data-vt] *::before,:root[data-vt] *::after{transition:none!important}" +
  ":root[data-vt]::view-transition-old(root),:root[data-vt]::view-transition-new(root){animation:none!important;mix-blend-mode:normal!important}";

export const storedTheme = (): Theme | null => {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "light" || value === "dark" ? value : null;
  } catch {
    return null;
  }
};

export const storeTheme = (theme: Theme): void => {
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // private mode: the switch still works for this page
  }
};

export const currentTheme = (): Theme => {
  const value = document.documentElement.dataset.theme;
  if (value === "dark" || value === "light") return value;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
};

const paintThemeMeta = (theme: Theme): void => {
  document
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute("content", theme === "dark" ? "#10141b" : "#f4efe6");
  for (const button of document.querySelectorAll<HTMLButtonElement>("button.theme")) {
    button.setAttribute("aria-pressed", String(theme === "dark"));
    button.setAttribute(
      "aria-label",
      theme === "dark" ? "Switch to light theme" : "Switch to dark theme",
    );
  }
};

export const applyTheme = (theme: Theme): void => {
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.style.colorScheme = theme;
  paintThemeMeta(theme);
};

const release = (generation: number): void => {
  if (generation !== token) return;
  token += 1;
  switching = false;
  for (const animation of liveAnims) animation.cancel();
  liveAnims = [];
  if (styleEl) styleEl.textContent = "";
  delete document.documentElement.dataset.vt;
};

let pressedButton: Element | null = null;
let armed = false;

// <button class="theme" direction="left"> or <html data-direction="left"> sweeps the tiles in a direction;
// without one they grow from a random corner or edge middle, never the same twice in a row.
const readDirection = (): Direction | null => {
  const button = pressedButton ?? document.querySelector("button.theme");
  const value = button?.getAttribute("direction") ?? document.documentElement.dataset.direction;
  return DIRECTIONS.find((direction) => direction === value) ?? null;
};

const canTransition = (): boolean =>
  typeof document.startViewTransition === "function" &&
  !window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const nextOrigin = (): readonly [number, number] => {
  let pick = Math.floor(Math.random() * ORIGINS.length);
  if (pick === lastOrigin) {
    pick = (pick + 1 + Math.floor(Math.random() * (ORIGINS.length - 1))) % ORIGINS.length;
  }
  lastOrigin = pick;
  return ORIGINS[pick] ?? [0, 0];
};

// A sweep across the grid: in a direction when the button names one, otherwise from a random corner or edge middle.
const tileFrames = (width: number, height: number): Keyframe[] => {
  let columns = Math.min(64, Math.max(4, Math.round(width / (width < MOBILE_WIDTH ? CELL_MOBILE : CELL))));
  let size = width / columns;
  let rows = Math.ceil(height / size);
  while (columns * rows > MAX_TILES && columns > 4) {
    columns -= 2;
    size = width / columns;
    rows = Math.ceil(height / size);
  }

  const direction = readDirection();
  const origin = direction ? null : nextOrigin();
  const startX = (origin?.[0] ?? 0) * width;
  const startY = (origin?.[1] ?? 0) * height;
  const farthest = Math.hypot(Math.max(startX, width - startX), Math.max(startY, height - startY)) || 1;
  const seed = Math.floor(Math.random() * 97);

  const cells: { x: number; y: number; start: number }[] = [];
  for (let row = 0; row < rows; row++) {
    for (let col = 0; col < columns; col++) {
      const u = col / Math.max(1, columns - 1);
      const v = row / Math.max(1, rows - 1);
      const along = direction
        ? { right: u, left: 1 - u, down: v, up: 1 - v, diagonal: (u + v) / 2 }[direction]
        : Math.min(1, Math.hypot((col + 0.5) * size - startX, (row + 0.5) * size - startY) / farthest);
      const jitter = ((col * 73 + row * 151 + seed) % 97) / 97; // repeatable "randomness"
      cells.push({ x: col * size, y: row * size, start: along * TILE_SWEEP + jitter * TILE_JITTER });
    }
  }

  return Array.from({ length: STEPS + 1 }, (_, step) => {
    const t = step / STEPS;
    let d = "";
    for (const { x, y, start } of cells) {
      const k = Math.min(1, Math.max(0, (t - start) / TILE_GROW));
      const side = (size + 1) * k; // +1px closes hairline seams between full tiles
      const inset = (size - side) / 2;
      d += `M${(x + inset).toFixed(1)} ${(y + inset).toFixed(1)}h${side.toFixed(1)}v${side.toFixed(1)}h${(-side).toFixed(1)}Z`;
    }
    return { clipPath: `path("${d}")` };
  });
};

const playTiles = (): Animation[] => {
  const root = document.documentElement;
  const frames = tileFrames(
    Math.max(1, window.innerWidth, root.clientWidth),
    Math.max(1, window.innerHeight, root.clientHeight),
  );
  return [
    root.animate(frames, {
      duration: REVEAL_MS,
      easing: "linear",
      fill: "both",
      pseudoElement: "::view-transition-new(root)",
    }),
  ];
};

export const toggleTheme = (): void => {
  if (armed || switching) return;
  armed = true;
  queueMicrotask(() => {
    armed = false;
  });
  const next: Theme = currentTheme() === "dark" ? "light" : "dark";
  storeTheme(next);

  if (!canTransition()) {
    applyTheme(next);
    return;
  }

  const style = clipStyle();
  const generation = ++token;
  switching = true;
  const root = document.documentElement;
  root.dataset.vt = "tiles";
  root.style.setProperty("--reveal-ms", `${REVEAL_MS}ms`);
  style.textContent = BASE_RULE;

  let transition: ViewTransition;
  const update = () => applyTheme(next);
  const supportsTypes = CSS.supports("selector(:active-view-transition-type(tiles))");
  try {
    transition = supportsTypes
      ? document.startViewTransition({ update, types: ["tiles"] })
      : document.startViewTransition(update);
  } catch {
    release(generation);
    applyTheme(next);
    return;
  }

  transition.ready.then(
    () => {
      if (generation !== token) return;
      try {
        liveAnims = playTiles();
      } catch {
        transition.skipTransition();
      }
    },
    () => release(generation),
  );

  transition.finished.then(
    () => release(generation),
    () => release(generation),
  );
  // never cut a running reveal off: skipping finishes the switch cleanly, a bare release would pop the new theme in
  window.setTimeout(() => {
    if (generation !== token) return;
    transition.skipTransition();
    release(generation);
  }, SAFETY_MS);
};

export const morphScope = (element: HTMLElement, update: () => void): void => {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    update();
    return;
  }
  const scoped = (
    element as HTMLElement & {
      startViewTransition?: (callback: () => void) => ViewTransition;
    }
  ).startViewTransition;
  if (typeof scoped === "function") {
    const mark = element.querySelector<HTMLElement>("[data-mark]");
    if (mark) mark.style.viewTransitionName = "mark";
    let transition: ViewTransition;
    try {
      transition = scoped.call(element, update);
    } catch {
      if (mark) mark.style.viewTransitionName = "none";
      update();
      return;
    }
    const clear = (): void => {
      if (mark) mark.style.viewTransitionName = "none";
    };
    transition.finished.then(clear, clear);
    return;
  }
  morphElement(element, update);
};

export const crossDocumentClick = (event: {
  metaKey: boolean;
  altKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  button: number;
  preventDefault: () => void;
  currentTarget: HTMLAnchorElement;
}): void => {
  if (event.metaKey || event.altKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
  event.preventDefault();
  window.location.assign(event.currentTarget.href);
};

const morphElement = (element: HTMLElement, update: () => void): void => {
  if (switching) return;
  if (!canTransition()) {
    update();
    return;
  }
  const generation = ++token;
  switching = true;
  element.style.viewTransitionName = "studio-window";
  const done = (): void => {
    if (generation !== token) return;
    token += 1;
    switching = false;
    element.style.viewTransitionName = "none";
  };
  let transition: ViewTransition;
  try {
    transition = document.startViewTransition(update);
  } catch {
    done();
    update();
    return;
  }
  transition.finished.then(done, done);
  window.setTimeout(done, 900);
};

export const followSystemTheme = (): (() => void) => {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const onChange = (event: MediaQueryListEvent): void => {
    if (switching || storedTheme()) return;
    applyTheme(event.matches ? "dark" : "light");
  };
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
};

const SUN =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"></circle><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"></path></svg>';

const MOON =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"></path></svg>';

let listening = false;
let stopSystem: (() => void) | null = null;

const defineElements = (): void => {
  if (typeof HTMLElement === "undefined" || typeof customElements === "undefined") return;

  class AppIcon extends HTMLElement {
    static get observedAttributes(): string[] {
      return ["name"];
    }

    connectedCallback(): void {
      this.draw();
    }

    attributeChangedCallback(): void {
      this.draw();
    }

    private draw(): void {
      const name = this.getAttribute("name") === "moon" ? "moon" : "sun";
      if (this.dataset.drawn === name) return;
      this.dataset.drawn = name;
      this.innerHTML = name === "moon" ? MOON : SUN;
    }
  }

  if (!customElements.get("app-icon")) customElements.define("app-icon", AppIcon);
};

const themeButtonFrom = (event: Event): HTMLButtonElement | null => {
  const target = event.target;
  const node = target instanceof Element ? target : target instanceof Node ? target.parentElement : null;
  const button = node?.closest("button.theme");
  return button instanceof HTMLButtonElement ? button : null;
};

const onThemeClick = (event: Event): void => {
  const button = themeButtonFrom(event);
  if (!button) return;
  event.preventDefault();
  pressedButton = button;
  toggleTheme();
};

const boundButtons = new WeakSet<HTMLButtonElement>();

const bindThemeButton = (button: HTMLButtonElement): void => {
  if (boundButtons.has(button)) return;
  boundButtons.add(button);
  button.type = "button";
  button.addEventListener("click", onThemeClick);
};

const bindThemeButtons = (): void => {
  document.querySelectorAll<HTMLButtonElement>("button.theme").forEach(bindThemeButton);
};

export const defineThemeButton = (): void => {
  defineElements();
  if (typeof document === "undefined") return;
  bindThemeButtons();
  if (!listening) {
    listening = true;
    document.addEventListener("click", onThemeClick, true);
    new MutationObserver(bindThemeButtons).observe(document.documentElement, {
      childList: true,
      subtree: true,
    });
  }
  stopSystem ??= followSystemTheme();
  applyTheme(currentTheme());
};

if (typeof document !== "undefined" && !listening) {
  listening = true;
  document.addEventListener("click", onThemeClick, true);
}