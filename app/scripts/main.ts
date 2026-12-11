import "../components/icons.ts";

import 'htmx.org';
import "./easter-egg.ts";
import { typeIn } from "./typers.ts";




// open a random skill on load (works with any number of skills)
const items = document.querySelectorAll<HTMLElement>('.skill-list .items .item');
const start = items[Math.floor(Math.random() * items.length)];

start?.addEventListener('htmx:after:init', () => start.click(), { once: true });


// mark the clicked skill as selected
document.addEventListener('htmx:after:request', (e) => {
    const { ctx } = e.detail;
    if (ctx.response?.status !== 200) return;

    const root = ctx.sourceElement;
    const group = root?.parentElement;
    if (!root || !group?.matches('[data-select-group]')) return;

    for (const element of group.children) {
        element.classList.remove('selected');
        element.setAttribute('aria-pressed', 'false');
    }
    root.classList.add('selected');
    root.setAttribute('aria-pressed', 'true');
});


// type the skill text in
document.addEventListener('htmx:after:swap', (e) => {
    const target = e.detail.ctx.target;
    if (target instanceof HTMLElement && target.id === 'skill_content') {
        typeIn(target, 8);
    }
});







const root = document.documentElement;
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





type Theme = "light" | "dark";

const themeButton = header?.querySelector<HTMLButtonElement>(".theme");
const systemDark: MediaQueryList = window.matchMedia("(prefers-color-scheme: dark)");
const reduceMotion: MediaQueryList = window.matchMedia("(prefers-reduced-motion: reduce)");

const storedTheme = (): Theme | null => {
  try {
    const value = localStorage.getItem("theme");
    return value === "light" || value === "dark" ? value : null;
  } catch {
    return null;
  }
};

const storeTheme = (theme: Theme): void => {
  try {
    localStorage.setItem("theme", theme);
  } catch {
    // storage blocked (private mode etc.): the switch still works for this page
  }
};

const currentTheme = (): Theme =>
  root.dataset.theme === "dark" || root.dataset.theme === "light"
    ? root.dataset.theme
    : systemDark.matches ? "dark" : "light";

const applyTheme = (theme: Theme): void => {
  root.dataset.theme = theme;
  themeButton?.setAttribute("aria-pressed", String(theme === "dark"));
  themeButton?.setAttribute("aria-label", theme === "dark" ? "Switch to light theme" : "Switch to dark theme");
};

applyTheme(currentTheme());

// follow the system setting until the visitor picks a theme
systemDark.addEventListener("change", (event: MediaQueryListEvent) => {
  if (!storedTheme()) applyTheme(event.matches ? "dark" : "light");
});

themeButton?.addEventListener("click", () => {
  const next: Theme = currentTheme() === "dark" ? "light" : "dark";
  storeTheme(next);

  if (!("startViewTransition" in document) || reduceMotion.matches) {
    applyTheme(next);
    return;
  }

  // new theme grows as a circle out of the button (View Transitions API)
  const box = themeButton.getBoundingClientRect();
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));

  const transition = document.startViewTransition(() => applyTheme(next));
  transition.ready
    .then(() => {
      root.animate(
        { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
        { duration: 550, easing: "cubic-bezier(0.22, 1, 0.36, 1)", pseudoElement: "::view-transition-new(root)" },
      );
    })
    .catch(() => {
      // transition skipped: the theme is already applied
    });
});




