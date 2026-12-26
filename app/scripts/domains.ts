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

const tablet = /Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1;
const REST = 30_000;

const stay = (): void => {
    if (!document.hidden) void fetch(tablet ? "/online?device=tablet" : "/online").catch(() => undefined);
};

if (tablet) stay();
setInterval(stay, REST);
document.addEventListener("visibilitychange", stay);

requestAnimationFrame(() => {
    document.documentElement.dataset.ready = "";
});
