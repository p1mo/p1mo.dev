// The most starred repositories: as many lines as fit next to the languages, the rest on demand. Without this file the whole
// list is there.

const list = document.querySelector<HTMLElement>(".ref-stats .star-list");
const more = document.querySelector<HTMLButtonElement>(".ref-stats .more");

if (list) {
  const items = [...list.children] as HTMLElement[];
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const languages = document.querySelectorAll(".ref-stats .legend li").length;
  // the height of mosaic and legend in lines of the list; never fewer than five
  const fits = Math.max(5, Math.min(8, 1 + Math.ceil(languages / 3)));
  const first = items.length <= fits + 1 ? items.length : fits;
  let open = false;

  const roll = (shown: HTMLElement[]): void => {
    if (calm.matches) return;
    shown.forEach((item, n) => {
      item.style.setProperty("--step", `${n}`);
      item.dataset.in = "";
    });
    setTimeout(() => shown.forEach((item) => delete item.dataset.in), 1200 + shown.length * 55);
  };

  const show = (): void => {
    items.forEach((item, n) => (item.hidden = !open && n >= first));
    if (!more) return;
    more.hidden = first === items.length;
    more.setAttribute("aria-expanded", String(open));
    more.textContent = open ? "- show less" : `+ ${items.length - first} more`;
  };

  show();
  roll(items.slice(0, first));

  more?.addEventListener("click", () => {
    const before = list.offsetHeight;
    open = !open;
    show();
    if (open) roll(items.slice(first));
    if (calm.matches) return;
    const after = list.offsetHeight;
    list.animate([{ height: `${before}px`, overflow: "clip" }, { height: `${after}px`, overflow: "clip" }], {
      duration: 260 + Math.min(260, Math.abs(after - before) * 0.4),
      easing: "cubic-bezier(0.3, 0.6, 0.1, 1)",
    });
  });
}

export {};
