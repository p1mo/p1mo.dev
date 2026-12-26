const RESET_MS = 1600;

const icon = (name: string): HTMLElement => {
  const element = document.createElement("app-icon");
  element.setAttribute("name", name);
  return element;
};

const addCopy = (line: HTMLElement): void => {
  const command = line.querySelector("code")?.textContent ?? "";
  if (!command) return;

  const button = document.createElement("button");
  button.type = "button";
  const copy = icon("copy");
  const done = icon("check");
  const status = document.createElement("span");
  status.className = "sr-only";
  status.setAttribute("aria-live", "polite");

  const show = (copied: boolean): void => {
    button.toggleAttribute("data-copied", copied);
    button.setAttribute("aria-label", copied ? "Copied" : `Copy ${command}`);
    status.textContent = copied ? "Copied" : "";
    copy.hidden = copied;
    done.hidden = !copied;
  };

  let timer = 0;
  button.addEventListener("click", async () => {
    await navigator.clipboard.writeText(command);
    show(true);
    clearTimeout(timer);
    timer = window.setTimeout(() => show(false), RESET_MS);
  });

  button.append(copy, done);
  line.append(button, status);
  show(false);
};

document.querySelectorAll<HTMLElement>(".gh-container .case .install").forEach(addCopy);

export {};
