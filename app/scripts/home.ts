

// The motion of the home page. Without this file, or with reduced motion, everything is simply there.

const home = document.querySelector<HTMLElement>(".home-container");

if (home && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
  if ("show" in document.documentElement.dataset) draw(home);
  build(home);
  light(home);
}

/** The picture draws itself, from the floor up. Works with every drawing whose lines have the class "pg-line". */
function draw(root: HTMLElement): void {
  const svg = root.querySelector<SVGSVGElement>(".heading .image svg");
  if (!svg) return;
  const view = svg.viewBox.baseVal;
  const lines = [...svg.querySelectorAll<SVGGeometryElement>(".pg-line")].filter((line) => !line.closest("defs, mask"));

  // read everything first, then start: no layout in between
  const plan = lines.map((line) => {
    const box = line.getBBox();
    const height = 1 - (box.y + box.height - view.y) / view.height; // 0 on the floor, 1 at the top
    return { line, length: Math.ceil(line.getTotalLength()) + 4, delay: 250 + Math.max(0, height) * 1000 };
  });

  for (const { line, length, delay } of plan) {
    const timing = { duration: 600 + Math.min(700, length * 0.7), delay, easing: "cubic-bezier(0.5, 0, 0.2, 1)", fill: "backwards" } as const;
    // a round line end would show as a dot before its turn, so the line has no width until then
    line.animate([{ strokeDasharray: `${length}`, strokeDashoffset: length }, { strokeDasharray: `${length}`, strokeDashoffset: 0 }], timing);
    line.animate([{ visibility: "hidden" }, { visibility: "visible" }], { duration: 1, delay, fill: "backwards" });
    line.animate([{ fillOpacity: 0 }, { fillOpacity: 0, offset: 0.7 }, { fillOpacity: getComputedStyle(line).fillOpacity }], timing);
  }

  // what is not a line (code on the screens, snow, lights) follows once the lines stand
  const rest = [...svg.querySelectorAll<SVGElement>("path, circle, rect, ellipse")].filter(
    (part) => !part.classList.contains("pg-line") && !part.closest("defs, mask"),
  );
  for (const part of rest) {
    part.animate([{ visibility: "hidden" }, { visibility: "visible" }], { duration: 1, delay: 1500 + Math.random() * 500, fill: "backwards" });
  }
}

/** Sections below the first screen build themselves when they are reached. */
function build(root: HTMLElement): void {
  const watch = new IntersectionObserver(
    (entries) => {
      for (const { isIntersecting, target } of entries) {
        if (!isIntersecting || !(target instanceof HTMLElement)) continue;
        watch.unobserve(target);
        target.dataset.build = "go";
        setTimeout(() => delete target.dataset.build, 2600);
      }
    },
    { rootMargin: "0px 0px -18% 0px" },
  );

  for (const section of root.querySelectorAll<HTMLElement>(".skill-list, .speak, .contact")) {
    if (section.getBoundingClientRect().top < innerHeight * 0.82) continue; // already in sight
    const cells = [...section.querySelectorAll<HTMLElement>(".item, .who li")];
    const top = cells[0]?.offsetTop ?? 0;
    const left = cells[0]?.offsetLeft ?? 0;
    for (const cell of cells) {
      // the wave runs from the upper left to the lower right
      const step = Math.round((cell.offsetTop - top) / cell.offsetHeight + (cell.offsetLeft - left) / cell.offsetWidth);
      cell.style.setProperty("--step", `${step}`);
    }
    section.dataset.build = "wait";
    watch.observe(section);
  }
}

/** The outline "Let's Talk" lights up around the pointer. */
function light(root: HTMLElement): void {
  const panel = root.querySelector<HTMLElement>(".contact");
  const shout = panel?.querySelector<HTMLElement>(".shout");
  if (!panel || !shout) return;

  let frame = 0;
  panel.addEventListener("pointermove", (event) => {
    if (event.pointerType !== "mouse" || panel.dataset.build) return;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      const box = shout.getBoundingClientRect();
      panel.style.setProperty("--light-x", `${Math.round(event.clientX - box.left)}px`);
      panel.style.setProperty("--light-y", `${Math.round(event.clientY - box.top)}px`);
      panel.dataset.light = "";
    });
  });
  panel.addEventListener("pointerleave", () => {
    cancelAnimationFrame(frame);
    delete panel.dataset.light;
  });
}