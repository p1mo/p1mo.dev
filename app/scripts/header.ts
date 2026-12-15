const header = document.querySelector<HTMLElement>("header");
const menuButton = header?.querySelector<HTMLButtonElement>(".menu");
const nav = header?.querySelector<HTMLElement>("nav");

if (header && menuButton && nav) {
  const desktop: MediaQueryList = window.matchMedia("(width >= 64rem)");

  const isOpen = (): boolean => header.hasAttribute("data-open");

  const setOpen = (open: boolean, focusButton = false): void => {
    header.toggleAttribute("data-open", open);
    menuButton.setAttribute("aria-expanded", String(open));
    menuButton.setAttribute("aria-label", open ? "Close menu" : "Open menu");
    if (!open && focusButton) menuButton.focus();
  };

  menuButton.addEventListener("click", () => setOpen(!isOpen()));

  // close after picking a link
  nav.addEventListener("click", (event: MouseEvent) => {
    if (event.target instanceof Element && event.target.closest("a")) setOpen(false);
  });

  // close on click outside
  document.addEventListener("click", (event: MouseEvent) => {
    if (isOpen() && event.target instanceof Node && !header.contains(event.target)) setOpen(false);
  });

  // close on Escape and give focus back to the button
  document.addEventListener("keydown", (event: KeyboardEvent) => {
    if (event.key === "Escape" && isOpen()) setOpen(false, true);
  });

  // reset when resizing to desktop
  desktop.addEventListener("change", (event: MediaQueryListEvent) => {
    if (event.matches) setOpen(false);
  });

  // mark the current page
  const clean = (path: string): string => path.replace(/\/$/, "") || "/";
  const current: string = clean(location.pathname);

  for (const link of nav.querySelectorAll<HTMLAnchorElement>("a:not(.mail)")) {
    if (clean(new URL(link.href).pathname) === current) {
      link.setAttribute("aria-current", "page");
    }
  }
}
