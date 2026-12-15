const title = document.querySelector<HTMLElement>(".home-container .heading .info .title");

const MIN = 28; // px: smaller than this and the name wraps between first and last name instead
const MAX = 96; // px: a very short name does not grow beyond this
const STROKE = 1.5; // px: the outline of the last name sticks out half of this on each side

const context = document.createElement("canvas").getContext("2d");

const fit = (): void => {
  if (!title || !context) return;

  const text = (title.textContent ?? "").replace(/\s+/g, " ").trim();
  context.font = `100px ${getComputedStyle(title).fontFamily}`;
  const metrics = context.measureText(text);
  const ink = metrics.actualBoundingBoxLeft + metrics.actualBoundingBoxRight; // the letters themselves, without side bearings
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
  void document.fonts.ready.then(fit); // Bungee changes the width once it has loaded
  new ResizeObserver(fit).observe(title.parentElement ?? title);
}



type SkillDetail = { name: string };

declare global {
  interface HTMLElementEventMap {
    "skill:select": CustomEvent<SkillDetail>;
    "skill:load": CustomEvent<SkillDetail & { text: string }>;
    "skill:error": CustomEvent<SkillDetail & { error: unknown }>;
  }
}

const TAG = "skill-selector";
const FADE_MS = 160;     // old text fades out while the new one loads
const GROW_MS = 380;     // the console glides to the height of the new text
const DEFAULT_SPEED = 8; // ms per character
const FAILED = "Could not load this skill. Click it again to retry.";

const reduced = (): boolean => matchMedia("(prefers-reduced-motion: reduce)").matches;

const wait = (ms: number, signal: AbortSignal): Promise<void> =>
  new Promise((resolve) => {
    if (ms <= 0 || signal.aborted) return resolve();
    const id = setTimeout(resolve, ms);
    signal.addEventListener("abort", () => { clearTimeout(id); resolve(); }, { once: true });
  });

function beats(ch: string, next: string | undefined): number {
  if (ch === "\n") return 8;
  const gap = next === undefined || /\s/.test(next);
  if (gap && ".!?:".includes(ch)) return 6;
  if (gap && ",;".includes(ch)) return 3;
  return 0;
}

function typeText(node: Text, text: string, msPerChar: number, signal: AbortSignal): Promise<void> {
  const chars = Array.from(text); // whole code points, no split emoji
  return new Promise((resolve) => {
    let i = 0;
    let last = performance.now();
    let due = 0;

    const tick = (now: number) => {
      if (signal.aborted) return resolve();
      due = Math.min(due + (now - last), 250); // a background tab must not dump everything at once
      last = now;
      while (i < chars.length && due >= msPerChar) {
        const ch = chars[i++] as string;
        node.appendData(ch);
        due -= msPerChar * (1 + beats(ch, chars[i]));
      }
      if (i < chars.length) requestAnimationFrame(tick);
      else resolve();
    };
    requestAnimationFrame(tick);
  });
}

function toText(data: unknown): string {
  if (typeof data === "string") return data;
  if (Array.isArray(data)) return data.map(String).join("\n");
  if (data && typeof data === "object" && "text" in data) return String((data as { text: unknown }).text);
  return "";
}

const make = (className: string, ...attrs: [string, string][]): HTMLSpanElement => {
  const el = document.createElement("span");
  el.className = className;
  for (const [key, value] of attrs) el.setAttribute(key, value);
  return el;
};

export class SkillSelector extends HTMLElement {
  #items: HTMLElement[] = [];
  #box!: HTMLElement;       // .console
  #ghost!: HTMLElement;     // invisible full text: gives the box its final height (and re-wraps on resize)
  #typed!: Text;            // the text node that is typed into
  #live!: HTMLElement;      // screen readers
  #current: string | null = null;
  #ctrl: AbortController | null = null;
  #cache = new Map<string, string>();
  #ready = false;

  connectedCallback(): void {
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", () => this.#init(), { once: true });
    } else {
      this.#init();
    }
  }

  disconnectedCallback(): void {
    this.#ctrl?.abort();
  }

  get selected(): string | null {
    return this.#current;
  }

  async select(name: string): Promise<void> {
    const item = this.#items.find((el) => el.dataset.skill === name);
    if (!item || (name === this.#current && this.#box.dataset.state !== "error")) return;

    this.#current = name;
    this.#mark(item);
    this.dispatchEvent(new CustomEvent("skill:select", { bubbles: true, detail: { name } }));

    this.#ctrl?.abort(); // a fast second click wins, the first one just stops
    const ctrl = new AbortController();
    this.#ctrl = ctrl;
    const { signal } = ctrl;
    const still = reduced();

    this.#box.dataset.state = "loading";
    this.#box.setAttribute("aria-busy", "true");

    let text: string;
    let failed = false;
    try {
      const [loaded] = await Promise.all([this.#load(name, signal), wait(still ? 0 : FADE_MS, signal)]);
      text = loaded;
    } catch (error) {
      if (signal.aborted) return;
      failed = true;
      text = FAILED;
      this.dispatchEvent(new CustomEvent("skill:error", { bubbles: true, detail: { name, error } }));
    }
    if (signal.aborted) return;

    await this.#show(text, signal, still);
    if (signal.aborted) return;

    this.#box.dataset.state = failed ? "error" : "ready";
    this.#box.removeAttribute("aria-busy");
  }

  #init(): void {
    if (this.#ready) return;
    const box = this.querySelector<HTMLElement>(".console");
    if (!box) return;
    this.#ready = true;

    this.#box = box;
    this.#items = [...this.querySelectorAll<HTMLElement>("[data-skill]")];

    const typed = make("out", ["aria-hidden", "true"]);
    this.#typed = typed.appendChild(document.createTextNode(""));
    this.#ghost = make("ghost", ["aria-hidden", "true"]);
    this.#live = make("sr", ["aria-live", "polite"]);
    box.removeAttribute("aria-live");
    box.replaceChildren(this.#ghost, typed, this.#live);
    box.dataset.state = "ready";

    this.addEventListener("click", (event) => {
      const item = (event.target as Element).closest<HTMLElement>("[data-skill]");
      if (item && this.contains(item) && item.dataset.skill) void this.select(item.dataset.skill);
    });

    this.addEventListener("keydown", (event) => {
      const at = this.#items.indexOf(event.target as HTMLElement);
      if (at < 0) return;
      const last = this.#items.length - 1;
      const to =
        event.key === "ArrowRight" ? (at === last ? 0 : at + 1) :
        event.key === "ArrowLeft" ? (at === 0 ? last : at - 1) :
        event.key === "Home" ? 0 :
        event.key === "End" ? last : -1;
      if (to < 0) return;
      event.preventDefault();
      this.#items[to]?.focus();
    });

    const first =
      this.getAttribute("initial") ??
      (this.hasAttribute("random")
        ? this.#items[Math.floor(Math.random() * this.#items.length)]?.dataset.skill
        : undefined);
    if (first) void this.select(first);
  }

  #mark(active: HTMLElement): void {
    // the line under a skill grows in from the side the previous one was on, and pulls back toward the new one
    const prev = this.#items.find((item) => item.classList.contains("selected"));
    if (prev && prev !== active) {
      const forward = this.#items.indexOf(active) > this.#items.indexOf(prev);
      active.style.setProperty("--line-origin", forward ? "left" : "right");
      prev.style.setProperty("--line-origin", forward ? "right" : "left");
    }

    for (const item of this.#items) {
      const on = item === active;
      item.classList.toggle("selected", on);
      item.setAttribute("aria-pressed", String(on));
    }
  }

  async #load(name: string, signal: AbortSignal): Promise<string> {
    const cached = this.#cache.get(name);
    if (cached !== undefined) return cached;

    const src = this.getAttribute("src");
    if (!src) throw new Error(`<${TAG}> needs a src attribute`);

    const response = await fetch(src.replace("{name}", encodeURIComponent(name)).replace(/\/$/, ""), {
      signal,
      headers: { Accept: "application/json, text/plain;q=0.8, text/html;q=0.5" },
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);

    const type = response.headers.get("content-type") ?? "";
    let text: string;
    if (type.includes("json")) {
      text = toText(await response.json());
    } else {
      const body = await response.text();
      text = type.includes("html")
        ? (new DOMParser().parseFromString(body, "text/html").body.textContent ?? "")
        : body;
    }

    text = text.trim();
    if (!text) throw new Error("empty response");
    this.#cache.set(name, text);
    this.dispatchEvent(new CustomEvent("skill:load", { bubbles: true, detail: { name, text } }));
    return text;
  }

  async #show(text: string, signal: AbortSignal, still: boolean): Promise<void> {
    const before = this.#box.offsetHeight;

    this.#typed.data = "";          // old text is already faded out
    this.#ghost.textContent = text; // the box now has its final height
    this.#live.textContent = text;
    this.#box.dataset.state = "typing";

    const after = this.#box.offsetHeight;
    if (!still && before !== after) {
      this.#box.animate(
        { blockSize: [`${before}px`, `${after}px`] },
        { duration: GROW_MS, easing: "cubic-bezier(0.32, 0.72, 0, 1)" },
      );
    }

    if (still) {
      this.#typed.data = text;
      return;
    }

    const speed = Number(this.getAttribute("speed"));
    await typeText(this.#typed, text, speed > 0 ? speed : DEFAULT_SPEED, signal);
    if (!signal.aborted) this.#typed.data = text;
  }
}

if (!customElements.get(TAG)) customElements.define(TAG, SkillSelector);