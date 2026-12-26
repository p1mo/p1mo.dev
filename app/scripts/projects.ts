// The projects page: counts the tasks, connects the tiles of the map with the entries of the board, opens the board and
// builds every panel when it is reached.

const page = document.querySelector<HTMLElement>(".project-container");
const calm = matchMedia("(prefers-reduced-motion: reduce)");

if (page) {
  for (const project of page.querySelectorAll<HTMLElement>(".project")) {
    connect(project); // before count(): tiles and entries are still in the same order
    count(project);
    board(project);
    light(project);
  }
  if (!calm.matches) build(page);
}

function count(project: HTMLElement): void {
  const tiles = [...project.querySelectorAll<HTMLElement>(".tile")];
  if (!tiles.length) return;
  const done = tiles.filter((tile) => tile.classList.contains("done")).length;
  const share = Math.floor((done / tiles.length) * 100); // 100 only when everything is done

  const write = (selector: string, text: string): void => {
    const target = project.querySelector<HTMLElement>(selector);
    if (target) target.textContent = text;
  };
  write(".percent", `${share}%`);
  write(".read", `${done} of ${tiles.length} done`);
  write(".board .count", `${tiles.length - done} open`);

  for (const branch of project.querySelectorAll<HTMLElement>(".branch")) {
    const leaves = branch.querySelectorAll(".leaf").length;
    const finished = branch.querySelectorAll(".leaf.done").length;
    const name = branch.firstElementChild as HTMLElement;
    name.style.setProperty("--part", `${finished / leaves}`);
    name.querySelector(".num")!.textContent = `${finished}/${leaves}`;
  }

  const lanes = [...project.querySelectorAll<HTMLElement>(".tiles")].map((lane) => lane.childElementCount);
  project.querySelector<HTMLElement>(".map")!.style.setProperty("--most", `${Math.max(...lanes)}`);

  // the board: single tasks of the first level stand together, a long part gets two columns while there is room
  const groups = project.querySelector<HTMLElement>(".groups");
  if (groups) {
    const single = [...groups.children].filter((part) => part.classList.contains("leaf"));
    if (single.length) {
      const loose = document.createElement("li");
      loose.className = "loose";
      const list = document.createElement("ul");
      list.append(...single);
      loose.append(list);
      groups.prepend(loose);
    }
    let free = 4 - groups.childElementCount;
    const parts = [...groups.children].map((part) => ({ part, size: part.querySelectorAll(".leaf").length }));
    for (const { part, size } of parts.sort((a, b) => b.size - a.size)) {
      if (free-- > 0 && size > 8) part.classList.add("wide");
    }
  }

  // the order in which tiles are laid and ticks are set
  project.querySelectorAll<HTMLElement>(".lanes li").forEach((lane, row) => {
    lane.querySelectorAll<HTMLElement>(".tile").forEach((tile, column) => tile.style.setProperty("--step", `${column + row * 2}`));
  });
  project.querySelectorAll<HTMLElement>(".leaf.done").forEach((leaf, n) => leaf.style.setProperty("--step", `${n}`));
}

/** A tile and its entry in the board are the same task: the pointer on one marks both. */
function connect(project: HTMLElement): void {
  const tiles = [...project.querySelectorAll<HTMLElement>(".tile")];
  const leaves = [...project.querySelectorAll<HTMLElement>(".leaf")];
  const read = project.querySelector<HTMLElement>(".read");
  if (!read) return;
  let quiet = "";
  let current = -1;

  const mark = (index: number): void => {
    if (index === current) return;
    if (current < 0) quiet = read.textContent ?? "";
    for (const [at, on] of [[current, false], [index, true]] as const) {
      tiles[at]?.toggleAttribute("data-on", on);
      leaves[at]?.toggleAttribute("data-on", on);
    }
    current = index;
    read.textContent = index < 0 ? quiet : (tiles[index]?.dataset.name ?? "");
    read.toggleAttribute("data-on", index >= 0);
  };

  const find = (target: EventTarget | null): number => {
    if (!(target instanceof Element)) return -1;
    const tile = target.closest<HTMLElement>(".tile");
    if (tile) return tiles.indexOf(tile);
    const leaf = target.closest<HTMLElement>(".leaf");
    return leaf ? leaves.indexOf(leaf) : -1;
  };

  project.addEventListener("pointerover", (event) => mark(find(event.target)));
  project.addEventListener("pointerleave", () => mark(-1));
}

/** The board slides open and shut in every browser. It can be turned around on the way. */
function board(project: HTMLElement): void {
  const details = project.querySelector<HTMLDetailsElement>(".board");
  const sheet = details?.querySelector<HTMLElement>(".sheet");
  if (!details || !sheet) return;
  let slide: Animation | null = null;

  details.querySelector("summary")!.addEventListener("click", (event) => {
    if (calm.matches) return;
    event.preventDefault();
    const from = details.open ? sheet.offsetHeight : 0;
    const opening = !details.open || details.hasAttribute("data-shut");
    slide?.cancel();
    details.open = true;
    details.toggleAttribute("data-shut", !opening);
    if (opening) details.dataset.open = "go";
    else delete details.dataset.open;
    const to = opening ? sheet.offsetHeight : 0;

    slide = sheet.animate([{ height: `${from}px` }, { height: `${to}px` }], {
      duration: 320 + Math.min(280, Math.abs(to - from) * 0.5),
      easing: "cubic-bezier(0.3, 0.6, 0.1, 1)",
    });
    slide.onfinish = () => {
      slide = null;
      if (opening) return;
      details.open = false;
      details.removeAttribute("data-shut");
    };
  });
}

/** The outline of a project without tasks lights up around the pointer. */
function light(project: HTMLElement): void {
  const shout = project.querySelector<HTMLElement>(".shout");
  if (!shout) return;
  let frame = 0;

  project.addEventListener("pointermove", (event) => {
    if (event.pointerType !== "mouse" || project.dataset.build) return;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      const box = shout.getBoundingClientRect();
      project.style.setProperty("--shout-x", `${Math.round(event.clientX - box.left)}px`);
      project.style.setProperty("--shout-y", `${Math.round(event.clientY - box.top)}px`);
      project.dataset.light = "";
    });
  });
  project.addEventListener("pointerleave", () => {
    cancelAnimationFrame(frame);
    delete project.dataset.light;
  });
}

function build(root: HTMLElement): void {
  const start = (project: HTMLElement, delay = 0): void => {
    setTimeout(() => {
      project.dataset.build = "go";
      roll(project);
      setTimeout(() => delete project.dataset.build, 2600);
    }, delay);
  };

  let sameTime = 0;
  const watch = new IntersectionObserver(
    (entries) => {
      sameTime = 0;
      for (const { isIntersecting, target } of entries) {
        if (!isIntersecting) continue;
        watch.unobserve(target);
        start(target as HTMLElement, sameTime++ * 160); // several at once, as on the first screen: one after the other
      }
    },
    { rootMargin: "0px 0px -12% 0px" },
  );

  for (const project of root.querySelectorAll<HTMLElement>(".project")) {
    project.dataset.build = "wait";
    watch.observe(project);
  }
}

/** The percentage counts up while the tiles are laid. */
function roll(project: HTMLElement): void {
  const percent = project.querySelector<HTMLElement>(".percent");
  if (!percent) return;
  const end = parseInt(percent.textContent ?? "", 10);
  const began = performance.now() + 350;
  const step = (now: number): void => {
    const t = Math.min(1, Math.max(0, (now - began) / 1000));
    percent.textContent = `${Math.round(end * (1 - (1 - t) ** 3))}%`;
    if (t < 1) requestAnimationFrame(step);
  };
  step(performance.now());
}
