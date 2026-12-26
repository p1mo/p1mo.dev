// Guests online and server stats in the footer: the button opens the popup (popovertarget), this file places it next to the
// button, makes it grow out of the button and keeps the numbers live. While the page is visible it calls /online, which is
// also how the server knows that this guest is still here (src/visitors.rs).

const toggle = document.querySelector<HTMLButtonElement>(".stats-toggle");
const pop = document.querySelector<HTMLElement>(".stats-pop");

if (toggle && pop) {
  const GAP = 26; // px between button and popup
  const EDGE = 12; // px to the window edge

  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const live = [...document.querySelectorAll<HTMLElement>("[data-live]")];
  const text = (name: string): string => live.find((part) => part.dataset.live === name)?.textContent?.trim() ?? "";

  const count = (name: string): number => Number(live.find((part) => part.dataset.live === name)?.dataset.value) || 0;

  const short = (value: number): string => {
    for (const [unit, suffix] of [[1_000_000_000, "B"], [1_000_000, "M"], [1_000, "K"]] as const) {
      if (value < unit) continue;
      const tenths = Math.floor(value / (unit / 10));
      return `${tenths < 100 ? tenths / 10 : Math.floor(tenths / 10)}${suffix}`;
    }
    return String(value);
  };

  for (const part of live) {
    const written = part.textContent?.trim() ?? "";
    if (!/^\d+$/.test(written)) continue;
    part.dataset.value = written;
    part.textContent = short(Number(written));
  }

  /** Meters and shares follow the numbers that are written in the page. */
  const measure = (): void => {
    for (const meter of pop.querySelectorAll<HTMLElement>("[data-of]")) {
      const value = Number.parseFloat(text(meter.dataset.of ?? "")); // "12.40%"
      meter.style.setProperty("--p", Number.isFinite(value) ? String(Math.min(Math.max(value / 100, 0), 1)) : "0");
    }
    const all = count("guests");
    for (const bar of pop.querySelectorAll<HTMLElement>("[data-share]")) {
      const share = all ? count(bar.dataset.share ?? "") / all : 0;
      bar.style.setProperty("--p", String(Math.min(share, 1)));
    }
    const [one, bot] = [count("guests") === 1, count("bots") === 1];
    const names = pop.querySelectorAll<HTMLElement>(".sum span");
    if (names[0]) names[0].textContent = one ? "guest" : "guests";
    if (names[1]) names[1].textContent = bot ? "bot" : "bots";
  };
  measure();

  type Live = { online: Record<string, number> } & Record<string, unknown>;

  const show = (data: Live): void => {
    const values: Record<string, unknown> = { ...data, ...data.online };
    for (const part of live) {
      const value = values[part.dataset.live ?? ""];
      if (typeof value !== "string" && typeof value !== "number") continue;
      if (typeof value === "number") part.dataset.value = String(value);
      const written = typeof value === "number" ? short(value) : value;
      if (part.textContent === written) continue;
      part.textContent = written;
      // a new sum rolls in from below
      if (part.parentElement?.className === "sum" && !calm.matches && pop.matches(":popover-open")) {
        part.animate([{ translate: "0 100%" }, { translate: "0 0" }], { duration: 420, easing: "cubic-bezier(0.2, 0.8, 0.1, 1)" });
      }
    }
    measure();
  };

  // an iPad calls itself a Mac, but no Mac has a touch screen
  const tablet = /Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1;
  const address = tablet ? "/online?device=tablet" : "/online";
  const REST = 30_000; // the server lets a guest go after 75 seconds
  const OPEN = 2_000;
  let timer = 0;
  let asked = Date.now(); // the page itself was the first call

  const plan = (): void => {
    clearTimeout(timer);
    if (document.hidden) return;
    const pause = pop.matches(":popover-open") ? OPEN : REST;
    timer = window.setTimeout(ask, Math.max(0, asked + pause - Date.now()));
  };

  const ask = async (): Promise<void> => {
    clearTimeout(timer);
    asked = Date.now();
    try {
      const response = await fetch(address, { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(5_000) });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      show((await response.json()) as Live);
      delete pop.dataset.stale;
    } catch {
      pop.dataset.stale = ""; // the last numbers stay
    }
    plan();
  };

  if (tablet || !text("guests")) void ask();
  else plan();
  document.addEventListener("visibilitychange", plan);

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
    const open = (event as ToggleEvent).newState === "open";
    toggle.setAttribute("aria-expanded", String(open));
    if (open) void ask();
    else plan();
  });
  window.addEventListener("resize", () => pop.matches(":popover-open") && place());
  window.addEventListener("scroll", () => pop.matches(":popover-open") && pop.hidePopover(), { passive: true });
}
