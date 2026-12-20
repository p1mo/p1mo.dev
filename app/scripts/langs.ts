// The language bar and its legend are one control: the language under the pointer (or focus) is marked
// in both, CSS steps everything else back. Without this file both parts still show everything.

const root = document.querySelector<HTMLElement>(".ref-stats .langs");

if (root) {
  const parts = Array.from(root.querySelectorAll<HTMLElement>(".bar > i[data-lang], .legend li[data-lang]"));
  let current = "";

  const mark = (lang: string): void => {
    if (lang === current) return;
    current = lang;
    for (const part of parts) part.toggleAttribute("data-active", lang !== "" && part.dataset.lang === lang);
    root.toggleAttribute("data-active", lang !== "");
  };

  const langOf = (target: EventTarget | null): string => (target instanceof Element ? (target.closest<HTMLElement>("[data-lang]")?.dataset.lang ?? "") : "");

  root.addEventListener("pointerover", (event) => mark(langOf(event.target)));
  root.addEventListener("pointerleave", () => mark(""));
  root.addEventListener("focusin", (event) => mark(langOf(event.target)));
  root.addEventListener("focusout", () => mark(""));
}
