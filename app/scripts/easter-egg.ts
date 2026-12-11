//
//      <easter-egg src="/easter-egg.json" tap-target=".heading .image" hint="..."></easter-egg>
// 
//      Triggers
//          keyboard: ↑ ↑ ↓ ↓ ← → ← → B A
//          touch:    the same code as swipes (up up down down left right left right), then tap tap for B A
//          optional: 5 quick taps / clicks on any element matching `tap-target`
// 
type EggData = {
    icon: string;
    title: string;
    message: string | null;
    duration: number;
    link: { label: string; href: string } | null;
};

type Step = "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "b" | "a";

const KONAMI: readonly Step[] = [ "ArrowUp", "ArrowUp", "ArrowDown", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowLeft", "ArrowRight", "b", "a", ];

const SWIPE_MIN = 30;   // px a finger has to travel to count as a swipe
const TAP_MAX = 10;     // px a finger may move and still count as a tap
const TAP_TIME = 300;   // ms a tap may take
const TAPS_NEEDED = 5;  // quick taps on tap-target
const TAPS_WINDOW = 2000;

const isStep = (key: string): key is Step => (KONAMI as readonly string[]).includes(key);
const isTyping = (target: EventTarget | null): boolean => target instanceof HTMLElement && (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));
const text = (value: unknown, max = 200): string | null => typeof value === "string" && value.trim() !== "" ? value.trim().slice(0, max) : null;

const safeHref = (value: unknown): string | null => {
    if (typeof value !== "string") return null;
    try {
        const url = new URL(value, location.href);
        return ["http:", "https:", "mailto:"].includes(url.protocol) ? url.href : null;
    } catch {
        return null;
    }
};

const parseEgg = (json: unknown): EggData => {
    if (typeof json !== "object" || json === null) throw new Error("response is not an object");
    const data = json as Record<string, unknown>;

    const title = text(data.title, 80);
    if (!title) throw new Error("missing \"title\"");

    const rawLink = typeof data.link === "object" && data.link !== null ? (data.link as Record<string, unknown>) : null;
    const linkLabel = text(rawLink?.label, 60);
    const linkHref = safeHref(rawLink?.href);

    const duration = typeof data.duration === "number" && Number.isFinite(data.duration) ? Math.min(Math.max(data.duration, 2000), 30000) : 7000;

    return {
        icon: text(data.icon, 8) ?? "🥚",
        title,
        message: text(data.message),
        duration,
        link: linkLabel && linkHref ? { label: linkLabel, href: linkHref } : null,
    };
};


class EasterEgg extends HTMLElement {
    #data: EggData | null = null;
    #loading: Promise<EggData | null> | null = null;
    #listeners: AbortController | null = null;
    #step = 0;
    #taps: number[] = [];
    #touch: { x: number; y: number; time: number } | null = null;

    connectedCallback(): void {
        if (!this.hasAttribute("popover")) this.setAttribute("popover", "manual");
        this.setAttribute("role", "status");

        this.#listeners = new AbortController();
        const signal = this.#listeners.signal;

        // keyboard
        document.addEventListener("keydown", (event) => {
            if (isTyping(event.target)) return;
            const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
            if (isStep(key)) this.#advance(key);
            else this.#step = 0;
        }, { signal });

        // touch: swipes for the arrows, taps for B and A
        document.addEventListener("touchstart", (event) => {
            const touch = event.touches.length === 1 ? event.touches[0] : undefined;
            this.#touch = touch ? { x: touch.clientX, y: touch.clientY, time: performance.now() } : null;
        }, { passive: true, signal });

        document.addEventListener("touchend", (event) => {
            const start = this.#touch;
            const touch = event.changedTouches[0];
            this.#touch = null;
            if (!start || !touch) return;

            const dx = touch.clientX - start.x;
            const dy = touch.clientY - start.y;
            const distance = Math.max(Math.abs(dx), Math.abs(dy));

            if (distance <= TAP_MAX && performance.now() - start.time <= TAP_TIME) {
                const expected = KONAMI[this.#step];
                this.#advance(expected === "b" || expected === "a" ? expected : "b");
            } else if (distance >= SWIPE_MIN) {
                if (Math.abs(dx) > Math.abs(dy)) this.#advance(dx > 0 ? "ArrowRight" : "ArrowLeft");
                else this.#advance(dy > 0 ? "ArrowDown" : "ArrowUp");
            }
        }, { passive: true, signal });

        // optional: quick taps / clicks on an element (delegated, so it also works for late content)
        const tapTarget = this.getAttribute("tap-target");
        if (tapTarget) {
            document.addEventListener("click", (event) => {
              if (!(event.target instanceof Element) || !event.target.closest(tapTarget)) return;
              const now = performance.now();
              this.#taps = [...this.#taps.filter((time) => now - time < TAPS_WINDOW), now];
              if (this.#taps.length >= TAPS_NEEDED) {
                  this.#taps = [];
                  void this.open();
              }
            }, { signal });
        }

        // the countdown bar (CSS animation on ::after) closes the notice when it runs out
        this.addEventListener("animationend", (event) => {
            if (event.animationName === "egg-timer") this.close();
        }, { signal });

        this.addEventListener("toggle", (event) => {
            const open = (event as ToggleEvent).newState === "open";
            document.documentElement.toggleAttribute("data-egg-open", open);
            this.dispatchEvent(new CustomEvent(open ? "egg:open" : "egg:close", { bubbles: true }));
        }, { signal });

        const hint = this.getAttribute("hint");
        if (hint) {
            console.log("%cHey, curious one 👋%c\n" + hint, "font: 700 14px monospace; color: #287A74;", "font: 12px monospace;");
        }
    }

    disconnectedCallback(): void {
        this.#listeners?.abort();
        this.#listeners = null;
        document.documentElement.removeAttribute("data-egg-open");
    }

    async open(): Promise<void> {
        if (this.matches(":popover-open")) return;
        const data = await this.#load();
        if (!data || !this.isConnected || this.matches(":popover-open")) return;
        this.#render(data);
        this.showPopover();
    }

    close(): void {
        if (this.matches(":popover-open")) this.hidePopover();
    }

    #advance(input: Step): void {
        this.#step = input === KONAMI[this.#step] ? this.#step + 1 : input === KONAMI[0] ? 1 : 0;
        if (this.#step === KONAMI.length) {
            this.#step = 0;
            void this.open();
        }
    }

    #load(): Promise<EggData | null> {
        if (this.#data) return Promise.resolve(this.#data);

        const src = this.getAttribute("src");
        if (!src) {
            console.warn("<easter-egg>: missing src attribute");
            return Promise.resolve(null);
        }

        // one request at a time; after an error the next trigger tries again
        this.#loading ??= fetch(src, { headers: { Accept: "application/json" } })
          .then((response) => {
              if (!response.ok) throw new Error(`HTTP ${response.status}`);
              return response.json() as Promise<unknown>;
          })
          .then((json) => (this.#data = parseEgg(json)))
          .catch((error: unknown) => {
              console.warn("<easter-egg>: could not load", src, error);
              return null;
          })
          .finally(() => {
              this.#loading = null;
          });

        return this.#loading;
    }

    #render(data: EggData): void {
        const element = <K extends keyof HTMLElementTagNameMap>(tag: K, className: string, content?: string) => {
            const node = document.createElement(tag);
            node.className = className;
            if (content !== undefined) node.textContent = content; // textContent: server data is never parsed as HTML
            return node;
        };

        const icon = element("span", "egg-icon", data.icon);
        icon.setAttribute("aria-hidden", "true");

        const body = element("div", "egg-text");
        body.append(element("strong", "egg-title", data.title));
        if (data.message) body.append(element("span", "egg-message", data.message));
        if (data.link) {
            const link = element("a", "egg-link", data.link.label);
            link.href = data.link.href;
            if (new URL(data.link.href).origin !== location.origin) {
                link.target = "_blank";
                link.rel = "noopener noreferrer";
            }
            body.append(link);
        }

        const close = element("button", "egg-close");
        close.type = "button";
        close.setAttribute("aria-label", "Close");
        const closeIcon = document.createElement("app-icon");
        closeIcon.setAttribute("name", "close");
        close.append(closeIcon);
        close.addEventListener("click", () => this.close());

        this.style.setProperty("--egg-duration", `${data.duration}ms`);
        this.replaceChildren(icon, body, close);
    }
}

if (!customElements.get("easter-egg")) {
    customElements.define("easter-egg", EasterEgg);
}

declare global {
    interface HTMLElementTagNameMap {
        "easter-egg": EasterEgg;
    }
}