// <app-image src="/a.webp" alt="Cover" fallback="Short text" icon="globe" zoom>
//
// Shows the picture. When there is no src, or it cannot be loaded, it shows a drawn tile instead: the fallback text
// (the alt text when there is none), or an <app-icon> when the box is small or there is no text.
// `small-text="GH"` shows that text instead of the icon when the box is small.
// `zoom` opens the picture full size in a dialog on click. `fit="contain"` stops it from being cropped.
//
// [data-gallery] turns the app-images inside it into a viewer: one big picture, a thumbnail row and a counter.
// A click on the big picture opens the dialog.

const SMALL = 96; // px; a box whose short side is below this shows the icon
const SWIPE = 40; // px

type State = "loading" | "ready" | "failed";

/** An icon of the page's own set: <app-icon name="...">. */
const makeIcon = (name: string): HTMLElement => {
  const el = document.createElement("app-icon");
  el.setAttribute("name", name);
  return el;
};

class AppImage extends HTMLElement {
  static observedAttributes = ["src", "alt", "fallback", "icon", "small-text"];

  readonly #img = document.createElement("img");
  readonly #note = document.createElement("span");
  readonly #text = document.createElement("span");
  readonly #icon = makeIcon("globe");
  readonly #size = new ResizeObserver(() => this.#render());
  #built = false;

  get state(): State {
    return (this.dataset.state as State | undefined) ?? "loading";
  }

  connectedCallback(): void {
    if (!this.#built) {
      this.#built = true;
      this.#img.decoding = "async";
      this.#img.loading = this.getAttribute("loading") === "eager" ? "eager" : "lazy";
      this.#img.addEventListener("load", () => this.#set("ready"));
      this.#img.addEventListener("error", () => this.#set("failed"));
      this.#note.className = "note";
      this.#note.setAttribute("aria-hidden", "true");
      this.#text.className = "words";
      this.#note.append(this.#icon, this.#text);
      this.append(this.#img, this.#note);
      if (this.hasAttribute("zoom") && !this.closest("a, button")) this.tabIndex = 0;
      this.#load();
    }
    this.#size.observe(this);
  }

  disconnectedCallback(): void {
    this.#size.disconnect();
  }

  attributeChangedCallback(name: string): void {
    if (!this.#built) return;
    if (name === "src") this.#load();
    else this.#render();
  }

  #load(): void {
    const src = this.getAttribute("src")?.trim() ?? "";
    if (!src) {
      this.#img.removeAttribute("src");
      this.#set("failed");
      return;
    }
    this.#set("loading");
    this.#img.src = src;
    if (this.#img.complete) this.#set(this.#img.naturalWidth > 0 ? "ready" : "failed");
  }

  #set(state: State): void {
    this.dataset.state = state;
    this.#render();
  }

  #render(): void {
    const alt = this.getAttribute("alt") ?? "";
    this.#img.alt = alt;
    const text = (this.getAttribute("fallback") ?? alt).trim();
    this.#text.textContent = text;
    this.#icon.setAttribute("name", this.getAttribute("icon") || "globe");
    const rect = this.getBoundingClientRect();
    const small = Math.min(rect.width, rect.height) < SMALL;
    const short = (this.getAttribute("small-text") ?? "").trim();
    if (small && short) {
      this.#text.textContent = short;
      this.dataset.view = "short";
    } else {
      this.dataset.view = small || text === "" ? "icon" : "text";
    }
    if (this.state === "failed" && alt) {
      this.setAttribute("role", "img");
      this.setAttribute("aria-label", alt);
    } else {
      this.removeAttribute("role");
      this.removeAttribute("aria-label");
    }
  }
}

if (!customElements.get("app-image")) customElements.define("app-image", AppImage);

// ---------------------------------------------------------------------------------------------------------------
// The dialog: the picture at its full size, one for the whole page
// ---------------------------------------------------------------------------------------------------------------

let dialog: HTMLDialogElement | null = null;
let dialogImg: HTMLImageElement | null = null;
let dialogCount: HTMLElement | null = null;
let dialogList: AppImage[] = [];
let dialogAt = 0;

const showInDialog = (index: number): void => {
  if (!dialogImg || !dialogCount) return;
  dialogAt = (index + dialogList.length) % dialogList.length;
  const source = dialogList[dialogAt];
  if (!source) return;
  dialogImg.src = source.getAttribute("src") ?? "";
  dialogImg.alt = source.getAttribute("alt") ?? "";
  const total = dialogList.length;
  dialogCount.textContent = total > 1 ? `${String(dialogAt + 1).padStart(2, "0")}/${String(total).padStart(2, "0")}` : "";
};

const OPEN_MS = 720;
const CLOSE_MS = 520;
const EASE_OUT = "cubic-bezier(0.16, 1, 0.3, 1)";
const EASE_IN_OUT = "cubic-bezier(0.7, 0, 0.2, 1)";
const RADIUS = 12; // px, the corner radius of the picture in the dialog

let flyTile: HTMLElement | null = null;

const reducedMotion = (): boolean => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** The picture as it looks inside `box` (the small tile): same centre, scaled like the tile shows it. */
const tileFrame = (box: DOMRect, full: DOMRect, source: AppImage | undefined): Keyframe => {
  const fit = source?.getAttribute("fit") === "contain" ? Math.min : Math.max;
  const scale = fit(box.width / full.width, box.height / full.height);
  const dx = box.left + box.width / 2 - (full.left + full.width / 2);
  const dy = box.top + box.height / 2 - (full.top + full.height / 2);
  const x = Math.max(0, (full.width - box.width / scale) / 2);
  const y = Math.max(0, (full.height - box.height / scale) / 2);
  return { transform: `translate(${dx}px, ${dy}px) scale(${scale})`, clipPath: `inset(${y}px ${x}px round ${RADIUS / scale}px)` };
};

const fullFrame: Keyframe = { transform: "none", clipPath: `inset(0px round ${RADIUS}px)` };

const releaseOrigin = (): void => {
  if (flyTile) flyTile.style.visibility = "";
  flyTile = null;
};

const closeDialog = async (): Promise<void> => {
  if (!dialog || !dialogImg || !dialog.open || dialog.hasAttribute("data-closing")) return;
  const source = dialogList[dialogAt];
  const target = source?.closest<HTMLElement>(".stage") ?? source ?? null;
  // the gallery shows the picture that was last seen in the dialog
  target?.dispatchEvent(new CustomEvent("viewed", { detail: dialogAt }));
  dialog.setAttribute("data-closing", "");

  const box = target?.getBoundingClientRect();
  const onScreen = box && box.width > 0 && box.bottom > 0 && box.top < innerHeight;
  if (onScreen && !reducedMotion()) {
    if (target !== flyTile) {
      releaseOrigin();
      flyTile = target;
      if (flyTile) flyTile.style.visibility = "hidden";
    }
    const full = dialogImg.getBoundingClientRect();
    await dialogImg.animate([fullFrame, tileFrame(box, full, source)], { duration: CLOSE_MS, easing: EASE_IN_OUT, fill: "forwards" })
      .finished.catch(() => undefined);
  } else if (!reducedMotion()) {
    await dialog.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 200, fill: "forwards" }).finished.catch(() => undefined);
  }
  dialog.close();
  dialog.removeAttribute("data-closing");
  dialog.getAnimations().forEach((a) => a.cancel());
  dialogImg.getAnimations().forEach((a) => a.cancel());
  releaseOrigin();
};

const stepDialog = async (to: number): Promise<void> => {
  if (!dialogImg || dialogList.length < 2) return;
  showInDialog(to);
  await dialogImg.decode().catch(() => undefined);
  if (!reducedMotion()) dialogImg.animate([{ opacity: 0.2, scale: "0.985" }, { opacity: 1, scale: "1" }], { duration: 380, easing: EASE_OUT });
};

const openDialog = async (list: AppImage[], clicked: AppImage): Promise<void> => {
  const available = list.filter((item) => item.state === "ready");
  if (available.length === 0 || dialog?.open) return;
  if (!dialog) {
    dialog = document.createElement("dialog");
    dialog.className = "shot-viewer";
    dialog.setAttribute("aria-label", "Image");
    dialogImg = document.createElement("img");
    dialogCount = document.createElement("span");
    dialogCount.className = "count";
    const close = document.createElement("button");
    close.type = "button";
    close.className = "close";
    close.setAttribute("aria-label", "Close");
    close.append(makeIcon("close"));
    close.addEventListener("click", () => void closeDialog());
    dialog.append(dialogImg, dialogCount, close);
    // a click on the dark area closes, a click on the picture shows the next one
    dialog.addEventListener("click", (e) => {
      if (e.target === dialog) void closeDialog();
      else if (e.target === dialogImg) void stepDialog(dialogAt + 1);
    });
    dialog.addEventListener("keydown", (e) => {
      if (e.key === "ArrowRight") void stepDialog(dialogAt + 1);
      if (e.key === "ArrowLeft") void stepDialog(dialogAt - 1);
    });
    // Esc closes with the same animation
    dialog.addEventListener("cancel", (e) => {
      e.preventDefault();
      void closeDialog();
    });
    document.body.append(dialog);
  }
  dialogList = available;
  showInDialog(Math.max(0, available.indexOf(clicked)));
  await dialogImg?.decode().catch(() => undefined);
  if (!dialog || !dialogImg) return;

  releaseOrigin();
  flyTile = clicked.closest<HTMLElement>(".stage") ?? clicked;
  const box = flyTile.getBoundingClientRect();
  dialog.showModal();
  if (!reducedMotion() && box.width > 0) {
    flyTile.style.visibility = "hidden";
    dialogImg.animate([tileFrame(box, dialogImg.getBoundingClientRect(), clicked), fullFrame], { duration: OPEN_MS, easing: EASE_OUT, fill: "backwards" });
  } else {
    releaseOrigin();
  }
};

// a single picture with `zoom`, outside of a gallery
document.addEventListener("click", (e) => {
  const image = (e.target as Element | null)?.closest("app-image[zoom]");
  if (!(image instanceof AppImage) || image.closest("[data-gallery]") || image.state !== "ready") return;
  // inside a link or a button the picture opens the dialog instead of following the link
  e.preventDefault();
  void openDialog([image], image);
});

document.addEventListener("keydown", (e) => {
  const image = (e.target as Element | null)?.closest("app-image[zoom]");
  if (e.key === "Enter" && image instanceof AppImage && !image.closest("[data-gallery]")) {
    openDialog([image], image);
    e.preventDefault();
  }
});

// ---------------------------------------------------------------------------------------------------------------
// The gallery
// ---------------------------------------------------------------------------------------------------------------

function mountGallery(gallery: HTMLElement): void {
  const images = Array.from(gallery.querySelectorAll<AppImage>(":scope > app-image"));
  if (images.length === 0 || gallery.hasAttribute("data-ready")) return;

  const stage = document.createElement("div");
  stage.className = "stage";
  stage.tabIndex = 0;
  stage.setAttribute("role", "button");
  stage.setAttribute("aria-label", "Show full size");
  stage.append(...images);

  const count = document.createElement("span");
  count.className = "count";
  count.setAttribute("aria-hidden", "true");
  stage.append(count);

  const buttons = images.map((image, i) => {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-label", `Image ${i + 1} of ${images.length}`);
    const thumb = document.createElement("app-image");
    thumb.setAttribute("src", image.getAttribute("src") ?? "");
    thumb.setAttribute("icon", image.getAttribute("icon") ?? "globe");
    thumb.setAttribute("fit", image.getAttribute("fit") ?? "cover");
    button.append(thumb);
    button.addEventListener("click", () => show(i));
    return button;
  });

  let current = -1;
  const show = (i: number): void => {
    const next = (i + images.length) % images.length;
    if (next === current) return;
    current = next;
    images.forEach((image, n) => image.toggleAttribute("data-on", n === next));
    buttons.forEach((button, n) => button.setAttribute("aria-current", String(n === next)));
    count.textContent = `${String(next + 1).padStart(2, "0")}/${String(images.length).padStart(2, "0")}`;
  };
  const open = (): void => {
    const image = images[current];
    if (image) openDialog(images, image);
  };

  // a click opens the dialog, a swipe on a touch screen only changes the picture
  let startX = 0;
  let swiped = false;
  stage.addEventListener("pointerdown", (e) => { startX = e.clientX; });
  stage.addEventListener("pointerup", (e) => {
    const dx = e.clientX - startX;
    swiped = images.length > 1 && e.pointerType !== "mouse" && Math.abs(dx) > SWIPE;
    if (swiped) show(current + (dx < 0 ? 1 : -1));
  });
  stage.addEventListener("viewed", (e) => show((e as CustomEvent<number>).detail));
  stage.addEventListener("click", () => {
    if (swiped) swiped = false;
    else open();
  });
  stage.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") { open(); e.preventDefault(); }
    if (images.length < 2) return;
    if (e.key === "ArrowRight") { show(current + 1); e.preventDefault(); }
    if (e.key === "ArrowLeft") { show(current - 1); e.preventDefault(); }
  });

  if (images.length === 1) {
    stage.setAttribute("data-single", "");
    count.remove();
  }

  const thumbs = document.createElement("div");
  thumbs.className = "thumbs";
  thumbs.append(...buttons);

  gallery.replaceChildren(stage, ...(images.length > 1 ? [thumbs] : []));
  gallery.setAttribute("data-ready", "");
  show(0);
}

document.querySelectorAll<HTMLElement>("[data-gallery]").forEach(mountGallery);