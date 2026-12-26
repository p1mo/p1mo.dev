const PAGE_SIZE = 5;

const two = (value: number): string => String(value).padStart(2, "0");

const arrow = (label: string, name: string): HTMLButtonElement => {
  const button = document.createElement("button");
  button.type = "button";
  button.setAttribute("aria-label", label);
  const icon = document.createElement("app-icon");
  icon.setAttribute("name", name);
  button.append(icon);
  return button;
};

const paginate = (list: HTMLElement): void => {
  const rows = [...list.querySelectorAll<HTMLElement>(":scope > .row")];
  const pages = Math.ceil(rows.length / PAGE_SIZE);
  if (pages < 2) return;

  const pager = document.createElement("div");
  pager.className = "pager";
  const back = arrow("Previous page", "caret-left");
  const next = arrow("Next page", "caret-right");
  const count = document.createElement("span");
  count.setAttribute("aria-live", "polite");
  pager.append(back, count, next);
  list.after(pager);

  let page = 0;

  const show = (to: number): void => {
    page = Math.min(Math.max(to, 0), pages - 1);
    rows.forEach((row, n) => (row.hidden = Math.floor(n / PAGE_SIZE) !== page));
    count.textContent = `${two(page + 1)}/${two(pages)}`;
    back.disabled = page === 0;
    next.disabled = page === pages - 1;
  };

  back.addEventListener("click", () => show(page - 1));
  next.addEventListener("click", () => show(page + 1));
  show(0);
};

document.querySelectorAll<HTMLElement>(".ref-container .rows").forEach(paginate);

export {};