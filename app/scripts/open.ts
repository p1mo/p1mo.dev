// The open sections of all pages: the fine lines and the headlines.

const calm = matchMedia("(prefers-reduced-motion: reduce)");
const REACH = 160; // px above and below a line in which it notices the pointer

// ---- lines: each one is drawn from the left when it is reached, a light runs ahead; later the light is where the pointer is ----

const rules = calm.matches ? [] : [...document.querySelectorAll<HTMLElement>(".rule")];

for (const rule of rules) {
  if (rule.getBoundingClientRect().top < innerHeight && !("show" in document.documentElement.dataset)) continue;
  rule.dataset.rule = "wait";
  new IntersectionObserver(
    ([entry], watch) => {
      if (!entry?.isIntersecting) return;
      watch.disconnect();
      rule.dataset.rule = "go";
      setTimeout(() => delete rule.dataset.rule, 1400);
    },
    { rootMargin: "0px 0px -8% 0px" },
  ).observe(rule);
}

if (rules.length) {
  let frame = 0;
  const light = (x: number, y: number): void => {
    // read all, then write all
    const near = rules.map((rule) => !rule.dataset.rule && Math.abs(rule.getBoundingClientRect().top - y) < REACH);
    rules.forEach((rule, n) => {
      if (near[n]) rule.style.setProperty("--rule-x", `${x}px`);
      rule.toggleAttribute("data-light", near[n]!);
    });
  };
  addEventListener("pointermove", (event) => {
    if (event.pointerType !== "mouse") return;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => light(event.clientX, event.clientY));
  }, { passive: true });
  document.documentElement.addEventListener("pointerleave", () => {
    cancelAnimationFrame(frame);
    for (const rule of rules) rule.removeAttribute("data-light");
  });
}

// ---- headlines: every letter gets a window of its own and rolls in when the headline is reached ----

for (const headline of document.querySelectorAll<HTMLElement>(".headline")) {
  const text = (headline.textContent ?? "").trim();
  const spoken = document.createElement("span");
  spoken.className = "sr-only";
  spoken.textContent = text;
  const reel = document.createElement("span");
  reel.className = "reel";
  reel.setAttribute("aria-hidden", "true");
  let n = 0;
  for (const word of text.split(/\s+/)) {
    const group = document.createElement("span");
    for (const letter of word) {
      const cell = document.createElement("i");
      cell.dataset.c = letter;
      cell.style.setProperty("--i", `${n++}`);
      group.append(cell);
    }
    reel.append(group);
  }
  headline.replaceChildren(spoken, reel);

  if (calm.matches) continue;
  // on the way from page to page what is in sight at once is simply there
  if (headline.getBoundingClientRect().top < innerHeight && !("show" in document.documentElement.dataset)) continue;
  headline.dataset.roll = "wait";
  new IntersectionObserver(
    ([entry], watch) => {
      if (!entry?.isIntersecting) return;
      watch.disconnect();
      headline.dataset.roll = "go";
      setTimeout(() => delete headline.dataset.roll, 1000 + n * 45);
    },
    { rootMargin: "0px 0px -8% 0px" },
  ).observe(headline);
}

export {};
