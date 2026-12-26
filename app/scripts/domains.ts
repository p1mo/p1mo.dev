import "../components/icons.ts";
import "./themes.ts";
import "./open.ts";

const domain = document.querySelector<HTMLElement>(".park .domain");
const host = location.hostname;

if (domain && host) {
    const dot = host.lastIndexOf(".");
    const name = domain.querySelector(".name");
    const tld = domain.querySelector(".tld");

    if (name && tld) {
        name.textContent = dot > 0 ? host.slice(0, dot) : host;
        tld.textContent = dot > 0 ? host.slice(dot) : "";
    }

    domain.style.setProperty("--len", String(host.length));
    document.title = `${host} – parked by p1mo.dev`;
}

requestAnimationFrame(() => {
    document.documentElement.dataset.ready = "";
});
