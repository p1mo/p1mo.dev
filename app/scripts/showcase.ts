// The showcase: one entry is open at a time, and all pictures share one stage. The picture does not fade, it is exchanged tile
// by tile, starting where the pointer was. Without this file every entry is open and every picture is there.

const show = document.querySelector<HTMLElement>(".gh-container .show");
const screens = show?.querySelector<HTMLElement>(".screens");

if (show && screens) {
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const buttons = [...show.querySelectorAll<HTMLButtonElement>(".case .name")];
  const pictures = [...screens.querySelectorAll<HTMLElement>(".screen")];
  const canvas = document.createElement("canvas");
  canvas.setAttribute("aria-hidden", "true");
  canvas.hidden = true;
  screens.append(canvas);
  const pen = canvas.getContext("2d");

  let current = 0;
  let frame = 0;

  /** The picture that shows in a screen right now, if it has arrived. */
  const imageOf = (screen: HTMLElement | undefined): HTMLImageElement | null => {
    const image = screen?.querySelector<HTMLImageElement>("app-image[data-on] img") ?? screen?.querySelector<HTMLImageElement>("app-image img");
    return image?.complete && image.naturalWidth ? image : null;
  };

  /** Puts the old picture on the canvas and takes it away in tiles, so the new one below comes out. */
  const dissolve = (old: HTMLElement | undefined): void => {
    cancelAnimationFrame(frame);
    canvas.hidden = true;
    const image = imageOf(old);
    const place = old?.querySelector<HTMLElement>(".stage") ?? old;
    if (!pen || !image || !place || calm.matches) return;

    const width = place.clientWidth;
    const height = place.clientHeight;
    const ratio = devicePixelRatio || 1;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    canvas.style.width = `${width}px`;
    canvas.style.height = `${height}px`;

    const fit = image.closest("app-image")?.getAttribute("fit") === "contain" ? Math.min : Math.max;
    const scale = fit(canvas.width / image.naturalWidth, canvas.height / image.naturalHeight);
    const w = canvas.width / scale;
    const h = canvas.height / scale;
    pen.imageSmoothingQuality = "high";
    pen.fillStyle = getComputedStyle(canvas).getPropertyValue("--background-1");
    pen.fillRect(0, 0, canvas.width, canvas.height);
    pen.drawImage(image, (image.naturalWidth - w) / 2, (image.naturalHeight - h) / 2, w, h, 0, 0, canvas.width, canvas.height);
    canvas.hidden = false;

    // whole pixels of the screen, about 40 tiles in a row
    const size = Math.max(6, Math.round(canvas.width / (width < 500 ? 26 : 44)));
    const columns = Math.ceil(canvas.width / size);
    const rows = Math.ceil(canvas.height / size);
    // the front starts in another corner every time and is torn by two waves
    const [x0, y0] = [Math.random() * columns, Math.random() < 0.5 ? 0 : rows];
    const far = Math.hypot(Math.max(x0, columns - x0), rows);
    const [a, b] = [Math.random() * 6, Math.random() * 6];
    const due = Array.from({ length: columns * rows }, (_, at) => {
      const x = at % columns;
      const y = Math.floor(at / columns);
      const wave = Math.sin(x * 0.31 + a) + Math.sin(y * 0.43 + b);
      return (Math.hypot(x - x0, y - y0) / far) * 620 + wave * 45 + Math.random() * 170 + 60;
    });
    const order = due.map((_, at) => at).sort((m, n) => due[m]! - due[n]!);

    let next = 0;
    const began = performance.now();
    const step = (now: number): void => {
      const time = now - began;
      while (next < order.length && due[order[next]!]! <= time) {
        const at = order[next++]!;
        pen.clearRect((at % columns) * size, Math.floor(at / columns) * size, size, size);
      }
      if (next < order.length) frame = requestAnimationFrame(step);
      else canvas.hidden = true;
    };
    frame = requestAnimationFrame(step);
  };

  const open = (index: number): void => {
    if (index === current || !buttons[index]) return;
    dissolve(pictures[current]);
    current = index;
    set();
  };

  const set = (): void => {
    buttons.forEach((button, n) => button.setAttribute("aria-expanded", String(n === current)));
    pictures.forEach((screen, n) => screen.toggleAttribute("data-on", n === current));
  };

  // a link to one entry (#uiicons) opens it
  const named = buttons.findIndex((button) => button.closest(".case")?.id === location.hash.slice(1));
  current = Math.max(0, named);
  screens.dataset.one = "";
  set();

  const reveal = (): void => {
    if (location.hash && buttons[current]?.closest(".case")?.id === location.hash.slice(1) && matchMedia("(width < 64rem)").matches) show.scrollIntoView();
  };
  reveal();

  show.addEventListener("click", (event) => {
    const button = event.target instanceof Element ? event.target.closest<HTMLButtonElement>(".case .name") : null;
    if (button) open(buttons.indexOf(button));
  });

  show.addEventListener("keydown", (event) => {
    const at = buttons.indexOf(event.target as HTMLButtonElement);
    const to = at < 0 ? -1 : event.key === "ArrowDown" ? (at + 1) % buttons.length : event.key === "ArrowUp" ? (at + buttons.length - 1) % buttons.length : -1;
    if (to < 0) return;
    event.preventDefault();
    buttons[to]!.focus();
    open(to);
  });

  addEventListener("hashchange", () => {
    open(buttons.findIndex((button) => button.closest(".case")?.id === location.hash.slice(1)));
    reveal();
  });
}

export {};
