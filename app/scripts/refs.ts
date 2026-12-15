// Turns every .case .shots strip into a small viewer: one big image, a thumbnail row and a counter.
// A click on the picture opens it at full size in a dialog.
// Without this file the strip still works (swipe / scroll), so the page never depends on it.

const SWIPE = 40; // px

const icon = (name: string): HTMLElement => {
  const el = document.createElement("app-icon");
  el.setAttribute("name", name);
  return el;
};

// One dialog for the whole page: the screenshot at its full size, whatever its shape.
let dialog: HTMLDialogElement | null = null;
let dialogImg: HTMLImageElement | null = null;
let dialogCount: HTMLElement | null = null;
let dialogList: HTMLImageElement[] = [];
let dialogAt = 0;

const showInDialog = (index: number): void => {
  if (!dialogImg || !dialogCount) return;
  dialogAt = (index + dialogList.length) % dialogList.length;
  const source = dialogList[dialogAt];
  if (!source) return;
  dialogImg.src = source.currentSrc || source.src;
  dialogImg.alt = source.alt;
  dialogCount.textContent = dialogList.length > 1 ? `${String(dialogAt + 1).padStart(2, "0")}/${String(dialogList.length).padStart(2, "0")}` : "";
};

const openDialog = (list: HTMLImageElement[], index: number): void => {
  if (!dialog) {
    dialog = document.createElement("dialog");
    dialog.className = "shot-viewer";
    dialog.setAttribute("aria-label", "Screenshot");
    dialogImg = document.createElement("img");
    dialogCount = document.createElement("span");
    dialogCount.className = "count";
    const close = document.createElement("button");
    close.type = "button";
    close.className = "close";
    close.setAttribute("aria-label", "Close");
    close.append(icon("close"));
    close.addEventListener("click", () => dialog?.close());
    dialog.append(dialogImg, dialogCount, close);
    // a click on the dark area closes, a click on the picture shows the next one
    dialog.addEventListener("click", (e) => {
      if (e.target === dialog) dialog?.close();
      else if (e.target === dialogImg && dialogList.length > 1) showInDialog(dialogAt + 1);
    });
    dialog.addEventListener("keydown", (e) => {
      if (e.key === "ArrowRight") showInDialog(dialogAt + 1);
      if (e.key === "ArrowLeft") showInDialog(dialogAt - 1);
    });
    document.body.append(dialog);
  }
  dialogList = list;
  showInDialog(index);
  dialog.showModal();
};

function setup(shots: HTMLElement): void {
  const imgs = Array.from(shots.querySelectorAll<HTMLImageElement>(":scope > img"));
  if (imgs.length === 0 || shots.hasAttribute("data-ready")) return;

  const stage = document.createElement("div");
  stage.className = "stage";
  stage.tabIndex = 0;
  stage.setAttribute("role", "button");
  stage.setAttribute("aria-label", "Show full size");
  stage.append(...imgs);

  const count = document.createElement("span");
  count.className = "count";
  count.setAttribute("aria-hidden", "true");
  stage.append(count);

  const buttons = imgs.map((img, i) => {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-label", `Screenshot ${i + 1} of ${imgs.length}`);
    const thumb = document.createElement("img");
    thumb.src = img.currentSrc || img.src;
    thumb.alt = "";
    thumb.loading = "lazy";
    button.append(thumb);
    button.addEventListener("click", () => show(i));
    return button;
  });

  let current = -1;
  const show = (i: number): void => {
    const next = (i + imgs.length) % imgs.length;
    if (next === current) return;
    current = next;
    imgs.forEach((img, n) => img.toggleAttribute("data-on", n === next));
    buttons.forEach((button, n) => button.setAttribute("aria-current", String(n === next)));
    count.textContent = `${String(next + 1).padStart(2, "0")}/${String(imgs.length).padStart(2, "0")}`;
  };

  // a click on the picture opens the dialog, a swipe on a touch screen only changes the picture
  let startX = 0;
  let swiped = false;
  stage.addEventListener("pointerdown", (e) => { startX = e.clientX; });
  stage.addEventListener("pointerup", (e) => {
    const dx = e.clientX - startX;
    swiped = imgs.length > 1 && e.pointerType !== "mouse" && Math.abs(dx) > SWIPE;
    if (swiped) show(current + (dx < 0 ? 1 : -1));
  });
  stage.addEventListener("click", () => {
    if (swiped) swiped = false;
    else openDialog(imgs, current);
  });
  stage.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") { openDialog(imgs, current); e.preventDefault(); }
    if (imgs.length < 2) return;
    if (e.key === "ArrowRight") { show(current + 1); e.preventDefault(); }
    if (e.key === "ArrowLeft") { show(current - 1); e.preventDefault(); }
  });

  if (imgs.length === 1) {
    stage.setAttribute("data-single", "");
    count.remove();
  }

  const thumbs = document.createElement("div");
  thumbs.className = "thumbs";
  thumbs.append(...buttons);

  shots.replaceChildren(stage, ...(imgs.length > 1 ? [thumbs] : []));
  shots.removeAttribute("tabindex");
  shots.setAttribute("data-ready", "");
  show(0);
}

document.querySelectorAll<HTMLElement>(".case .shots").forEach(setup);