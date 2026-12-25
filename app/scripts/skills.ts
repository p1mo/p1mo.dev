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
  #name!: HTMLElement;      // the language in the command line above the text
  #pick!: HTMLElement;      // the tile behind the selected cell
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
    this.#name.textContent = (item.textContent ?? "").trim().toLowerCase();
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
    const cmd = make("cmd", ["aria-hidden", "true"]);
    this.#name = document.createElement("b");
    cmd.append("$ about ", this.#name);
    box.replaceChildren(cmd, this.#ghost, typed, this.#live);
    box.dataset.state = "ready";

    this.#pick = document.createElement("div");
    this.#pick.className = "pick";
    this.#pick.setAttribute("aria-hidden", "true");
    this.#pick.hidden = true;
    this.#items[0]?.parentElement?.prepend(this.#pick);
    new ResizeObserver(() => this.#place(false)).observe(this);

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

  #place(glide: boolean): void {
    const cell = this.#items.find((item) => item.classList.contains("selected"));
    if (!cell) return;
    const pick = this.#pick;
    const from = pick.hidden ? "" : getComputedStyle(pick).transform;
    pick.hidden = false;
    pick.style.width = `${cell.offsetWidth}px`;
    pick.style.height = `${cell.offsetHeight}px`;
    const to = `translate(${cell.offsetLeft}px, ${cell.offsetTop}px)`;
    pick.getAnimations().forEach((animation) => animation.cancel());
    pick.style.transform = to;
    if (glide && from && !reduced()) {
      pick.animate([{ transform: from }, { transform: to }], { duration: 420, easing: "cubic-bezier(0.3, 0.6, 0.1, 1)" });
    }
  }

  #mark(active: HTMLElement): void {
    for (const item of this.#items) {
      const on = item === active;
      item.classList.toggle("selected", on);
      item.setAttribute("aria-pressed", String(on));
    }
    this.#place(true);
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