// <skill-selector>: shows one language at a time. The buttons are the source: their names, their logos, and the address of the text
// about them (src). After "pause" seconds it is the turn of the next one, until somebody chooses.

type SkillDetail = { name: string };

declare global {
  interface HTMLElementEventMap {
    "skill:select": CustomEvent<SkillDetail>;
    "skill:load": CustomEvent<SkillDetail & { text: string }>;
    "skill:error": CustomEvent<SkillDetail & { error: unknown }>;
  }
}

const TAG = "skill-selector";
const FAILED = "Could not load this skill. Click it again to retry.";


const HELLO: Record<string, string> = {
  rust: `fn main() {
    let name = "Martin";
    println!("Hello, I'm {name}");
}`,
  go: `package main

import "fmt"

func main() {
    fmt.Println("Hello, I'm Martin")
}`,
  zig: `const print = @import("std").debug.print;

pub fn main() void {
    print("Hello, I'm Martin\\n", .{});
}`,
  js: `const name = "Martin";

console.log(\`Hello, I'm \${name}\`);`,
  py: `name = "Martin"

print(f"Hello, I'm {name}")`,
  julia: `name = "Martin"

println("Hello, I'm $name")`,
  ts: `const hello = (name: string): string =>
    \`Hello, I'm \${name}\`;

console.log(hello("Martin"));`,
  c: `#include <stdio.h>

int main(void) {
    printf("Hello, I'm Martin\\n");
    return 0;
}`,
  cplus: `#include <print>

int main() {
    std::println("Hello, I'm Martin");
}`,
  php: `<?php

$name = "Martin";

echo "Hello, I'm {$name}\\n";`,
  kotlin: `fun main() {
    val name = "Martin"
    println("Hello, I'm $name")
}`,
  swift: `let name = "Martin"

print("Hello, I'm \\(name)")`,
};

const TOKENS =
  /(?<t>"(?:\\.|[^"\\])*"|`[^`]*`|<[a-z.]+>)|(?<k><\?php|#include|\b(?:fn|let|package|import|func|const|pub|void|return|int|string|echo|fun|val)\b)/g;

const reduced = matchMedia("(prefers-reduced-motion: reduce)");

function toText(data: unknown): string {
  if (typeof data === "string") return data;
  if (Array.isArray(data)) return data.map(String).join("\n");
  if (data && typeof data === "object" && "text" in data) return String((data as { text: unknown }).text);
  return "";
}


function paint(line: string): HTMLSpanElement {
  const row = document.createElement("span");
  let end = 0;
  for (const match of line.matchAll(TOKENS)) {
    const word = document.createElement("span");
    word.className = match.groups?.k ? "k" : "t";
    word.textContent = match[0];
    row.append(line.slice(end, match.index), word);
    end = match.index + match[0].length;
  }
  row.append(line.slice(end));
  return row;
}

export class SkillSelector extends HTMLElement {
  #items: HTMLElement[] = [];
  #word!: HTMLElement;
  #glyph!: HTMLElement;
  #about!: HTMLElement;
  #code!: HTMLElement;
  #lens: HTMLElement | null = null;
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
    if (!item || (name === this.#current && this.#about.dataset.state !== "error")) return;

    const first = this.#current === null;
    this.#current = name;
    for (const other of this.#items) {
      other.classList.toggle("selected", other === item);
      other.setAttribute("aria-pressed", String(other === item));
    }
    this.#slide(!first);
    this.#swap(item, first);
    this.#write(HELLO[name] ?? "");
    this.dispatchEvent(new CustomEvent("skill:select", { bubbles: true, detail: { name } }));

    this.#ctrl?.abort(); // a fast second click wins, the first one just stops
    const { signal } = (this.#ctrl = new AbortController());
    try {
      const text = await this.#load(name, signal);
      if (!signal.aborted) this.#say(text, "ready");
    } catch (error) {
      if (signal.aborted) return;
      this.#say(FAILED, "error");
      this.dispatchEvent(new CustomEvent("skill:error", { bubbles: true, detail: { name, error } }));
    }
  }

  #init(): void {
    const [word, glyph, about, code] = [".word", ".glyph", ".about", ".code"].map((part) => this.querySelector<HTMLElement>(part));
    if (this.#ready || !word || !glyph || !about || !code) return;
    this.#ready = true;
    [this.#word, this.#glyph, this.#about, this.#code] = [word, glyph, about, code];
    this.#items = [...this.querySelectorAll<HTMLElement>("[data-skill]")];
    this.#layer();

    this.addEventListener("click", (event) => {
      const item = (event.target as Element).closest<HTMLElement>("[data-skill]");
      if (!item?.dataset.skill) return;
      delete this.dataset.auto; // from now on the visitor decides
      about.setAttribute("aria-live", "polite");
      void this.select(item.dataset.skill);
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

    // the line in the selected tab is the clock (skills.css): when it is full, the next one follows
    const pause = Number(this.getAttribute("pause"));
    if (pause > 0) {
      this.style.setProperty("--pause", `${pause}s`);
      this.dataset.auto = "";
      this.addEventListener("animationend", (event) => {
        if (event.animationName !== "skill-turn" || !("auto" in this.dataset)) return;
        const at = this.#items.findIndex((item) => item.dataset.skill === this.#current);
        void this.select(this.#items[(at + 1) % this.#items.length]?.dataset.skill ?? "");
      });
      new IntersectionObserver(([entry]) => this.toggleAttribute("data-away", !entry?.isIntersecting)).observe(this);
    }

    const start =
      this.getAttribute("initial") ??
      this.#items[this.hasAttribute("random") ? Math.floor(Math.random() * this.#items.length) : 0]?.dataset.skill;
    if (start) void this.select(start);
  }


  #layer(): void {
    const row = this.#items[0]?.parentElement;
    if (!row) return;
    this.#lens = document.createElement("div");
    this.#lens.className = "lens";
    this.#lens.inert = true;
    this.#lens.setAttribute("aria-hidden", "true");
    for (const item of this.#items) {
      const copy = document.createElement("span");
      copy.className = item.className;
      copy.append(...[...item.childNodes].map((part) => part.cloneNode(true)));
      this.#lens.append(copy);
    }
    row.append(this.#lens);
    // other columns, other places: the tile is there at once
    new ResizeObserver(() => this.#slide(false)).observe(row);
  }


  #slide(smooth: boolean): void {
    const lens = this.#lens;
    const at = this.#items.findIndex((item) => item.dataset.skill === this.#current);
    const item = this.#items[at];
    const row = item?.parentElement;
    if (!lens || !item || !row) return;
    [...lens.children].forEach((copy, n) => copy.classList.toggle("selected", n === at));
    lens.toggleAttribute("data-slide", smooth);
    const [left, top] = [item.offsetLeft, item.offsetTop];
    lens.style.setProperty("--left", `${left}px`);
    lens.style.setProperty("--top", `${top}px`);
    lens.style.setProperty("--right", `${row.clientWidth - left - item.offsetWidth}px`);
    lens.style.setProperty("--bottom", `${row.clientHeight - top - item.offsetHeight}px`);
  }


  #swap(item: HTMLElement, first: boolean): void {
    const name = document.createElement("span");
    [...(item.textContent ?? "").trim()].forEach((letter, n) => {
      const cell = document.createElement("i");
      cell.textContent = letter;
      cell.style.setProperty("--i", `${n}`);
      name.append(cell);
    });
    const logo = item.querySelector(":scope > app-icon")?.cloneNode() as HTMLElement | undefined;
    logo?.style.setProperty("--i", "2");

    if (first || reduced.matches) {
      this.#word.replaceChildren(name);
      this.#glyph.replaceChildren(...(logo ? [logo] : []));
      return;
    }

    // at most one old name is on its way out, however fast the clicks come
    while (this.#word.children.length > 1) this.#word.firstElementChild?.remove();
    while (this.#glyph.children.length > 1) this.#glyph.firstElementChild?.remove();
    const gone = [...this.#word.children, ...this.#glyph.children];
    const old = [...this.#word.querySelectorAll<HTMLElement>("i"), ...this.#glyph.querySelectorAll<HTMLElement>("app-icon")];
    const fresh = [...name.children, ...(logo ? [logo] : [])] as HTMLElement[];
    for (const part of old) part.dataset.move = "out";
    for (const part of fresh) part.dataset.move = "in";
    this.#word.append(name);
    if (logo) this.#glyph.append(logo);
    setTimeout(() => gone.forEach((part) => part.remove()), 450);
  }

  #write(code: string): void {
    let at = 0;
    const rows = (code ? code.split("\n") : []).map((line) => {
      const row = paint(line);
      row.style.setProperty("--len", `${Math.max(1, line.length)}`);
      row.style.setProperty("--at", `${at}`);
      at += line.length;
      return row;
    });
    this.#code.replaceChildren(...rows); // new elements, so their animation starts anew
    this.#code.toggleAttribute("data-type", !reduced.matches);
  }

  #say(text: string, state: "ready" | "error"): void {
    this.#about.textContent = text;
    this.#about.dataset.state = state;
    if (reduced.matches) return;
    this.#about.removeAttribute("data-type");
    void this.#about.offsetWidth; // the same animation once more
    this.#about.dataset.type = "";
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
}

if (!customElements.get(TAG)) customElements.define(TAG, SkillSelector);