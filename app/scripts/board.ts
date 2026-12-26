import { Badge } from "@vemox/vanilla-ui/badge";
import { Button } from "@vemox/vanilla-ui/button";
import { Card } from "@vemox/vanilla-ui/card";
import { DataTable } from "@vemox/vanilla-ui/data-table";
import { LogViewer } from "@vemox/vanilla-ui/log-viewer";
import { SegmentedControl } from "@vemox/vanilla-ui/segmented-control";
import { Stat } from "@vemox/vanilla-ui/stat";
import { Tabs } from "@vemox/vanilla-ui/tabs";
import { DonutChart, LineChart } from "@vemox/vanilla-charts";

import "@vemox/vanilla-ui/styles/base.css";
import "@vemox/vanilla-ui/badge/styles.css";
import "@vemox/vanilla-ui/button/styles.css";
import "@vemox/vanilla-ui/card/styles.css";
import "@vemox/vanilla-ui/data-table/styles.css";
import "@vemox/vanilla-ui/log-viewer/styles.css";
import "@vemox/vanilla-ui/segmented-control/styles.css";
import "@vemox/vanilla-ui/stat/styles.css";
import "@vemox/vanilla-ui/tabs/styles.css";
import "@vemox/vanilla-charts/style.css";

import { short } from "../components/short.ts";
import "../components/icons.ts";
import "./themes.ts";

type Sample = { at: number; website: number; park: number; bots: number; cpu: number; ram: number };
type Domain = { host: string; target: string; serves: string };
type Repository = { owner: string; repo: string; language: string | null; stars: number; forks: number; updated_at: string | null };
type Github = {
    synced: string;
    repos: number;
    stars: number;
    forks: number;
    commits: number;
    languages: { name: string; bytes: number }[];
    repositories: Repository[];
};
type Block = { visitor: string; failures: number; seconds: number };
type Attempt = { id: number; at: number; visitor: string; result: string; count: number };
type Entry = { id: number; at: number; site: string; method: string; path: string; status: number; ms: number; visitor: string; client: string };
type Visitor = {
    id: number;
    visitor: string;
    kind: string;
    category: string;
    client: string;
    system: string;
    device: string;
    language: string;
    domain: string;
    tld: string;
    from: string;
    country: string;
    agent: string;
    site: string;
    path: string;
    requests: number;
    first: number;
    last: number;
};
type Board = {
    online: { guests: number; desktop: number; phone: number; tablet: number; bots: number; website: number; park: number };
    server: { uptime: string; cpu: string; cores: number; ram: string; ram_total: string };
    history: Sample[];
    domains: Domain[];
    github: Github | null;
    blocks: Block[];
    attempts: Attempt[];
    log: Entry[];
    visitors: Visitor[];
};

const REST = 10_000;
const LIVE = 2_000;
const FAST = 5_000;
const LANGUAGES = 6;
const RANGES = [
    { value: "5m", label: "5 min" },
    { value: "1h", label: "1h" },
    { value: "6h", label: "6h" },
    { value: "24h", label: "24h" },
    { value: "7d", label: "7d" },
    { value: "30d", label: "30d" },
    { value: "all", label: "All" },
];

const board = document.querySelector<HTMLElement>(".board");
const state = document.querySelector<HTMLElement>(".board .state");
const logout = document.querySelector<HTMLFormElement>(".board .bar form");

const element = (className: string, ...children: Node[]): HTMLDivElement => {
    const node = document.createElement("div");
    node.className = className;
    node.append(...children);
    return node;
};

const storedRange = (): string => {
    try {
        const stored = localStorage.getItem("stats-range");
        return RANGES.some((option) => option.value === stored) ? stored! : "1h";
    } catch {
        return "1h";
    }
};

let range = storedRange();

const clock = (at: number): string => {
    const date = new Date(at * 1000);
    if (range === "all") return date.toLocaleDateString([], { day: "2-digit", month: "2-digit", year: "2-digit" });
    if (range === "7d" || range === "30d") return date.toLocaleString([], { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
    return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: range === "5m" ? "2-digit" : undefined });
};

const stats = {
    guests: Stat({ label: "Guests online", value: "–" }),
    website: Stat({ label: "On p1mo.dev", value: "–" }),
    park: Stat({ label: "On domain park", value: "–" }),
    bots: Stat({ label: "Bots, last 5 min", value: "–" }),
    uptime: Stat({ label: "Uptime", value: "–" }),
    cpu: Stat({ label: "CPU", value: "–" }),
    ram: Stat({ label: "RAM", value: "–" }),
    repos: Stat({ label: "Repositories", value: "–" }),
    stars: Stat({ label: "Stars", value: "–" }),
    forks: Stat({ label: "Forks", value: "–" }),
    commits: Stat({ label: "Commits", value: "–" }),
};

const chartBox = (title: string, className = ""): { card: HTMLElement; box: HTMLElement } => {
    const box = element("chart");
    const card = Card({ title, children: box, className });
    return { card, box };
};

const visitors = chartBox("Visitors", "wide");
const devices = chartBox("Devices");
const cpu = chartBox("CPU %");
const ram = chartBox("RAM MiB");

const ranges = SegmentedControl({
    options: RANGES,
    defaultValue: range,
    size: "sm",
    onChange: (value) => {
        range = value;
        try {
            localStorage.setItem("stats-range", value);
        } catch {}
        void ask();
    },
});
ranges.setAttribute("aria-label", "Time range of the charts");

const overview = element(
    "overview",
    element("figures", stats.guests, stats.website, stats.park, stats.bots, stats.uptime, stats.cpu, stats.ram),
    element("range", ranges),
    element("charts", visitors.card, devices.card, cpu.card, ram.card),
);

const table = DataTable({
    label: "Registered domains",
    rows: [],
    getRowId: (row: Domain) => row.host,
    searchPlaceholder: "Search domains",
    columnToggle: false,
    columns: [
        {
            key: "host",
            header: "Domain",
            sortable: true,
            cell: (host: string) => Object.assign(document.createElement("a"), { href: `https://${host}`, textContent: host, rel: "noreferrer", target: "_blank" }),
        },
        { key: "serves", header: "Serves", sortable: true, cell: (serves: string) => Badge({ label: serves, variant: serves === "external" ? "neutral" : "primary" }) },
        { key: "target", header: "Target", sortable: true },
    ],
});

const repositories = DataTable({
    label: "Cached repositories",
    rows: [],
    getRowId: (row: Repository) => `${row.owner}/${row.repo}`,
    searchPlaceholder: "Search repositories",
    columnToggle: false,
    emptyMessage: "Nothing cached yet",
    columns: [
        {
            key: "repo",
            header: "Repository",
            sortable: true,
            accessor: (row: Repository) => `${row.owner}/${row.repo}`,
            cell: (name: string) => Object.assign(document.createElement("a"), { href: `https://github.com/${name}`, textContent: name, rel: "noreferrer", target: "_blank" }),
        },
        { key: "language", header: "Language", sortable: true, cell: (language: string | null) => language ?? "–" },
        { key: "stars", header: "Stars", sortable: true, cell: (stars: number) => short(stars) },
        { key: "forks", header: "Forks", sortable: true, cell: (forks: number) => short(forks) },
        { key: "updated_at", header: "Updated", sortable: true, cell: (updated: string | null) => updated?.slice(0, 10) ?? "–" },
    ],
});

const synced = document.createElement("p");
synced.className = "synced";
synced.textContent = "Nothing cached yet";

const languages = chartBox("Languages KiB");

const github = element(
    "github",
    synced,
    element("figures", stats.repos, stats.stars, stats.forks, stats.commits),
    languages.card,
    repositories,
);

const blocks = DataTable({
    label: "Blocked visitors",
    rows: [],
    getRowId: (row: Block) => row.visitor,
    searchable: false,
    columnToggle: false,
    emptyMessage: "Nobody is blocked",
    columns: [
        { key: "visitor", header: "Visitor" },
        { key: "failures", header: "Wrong keys" },
        { key: "seconds", header: "Free in", cell: (seconds: number) => `${Math.ceil(seconds / 60)} min` },
    ],
});

const attempts = DataTable({
    label: "Login attempts",
    rows: [],
    getRowId: (row: Attempt) => row.id,
    searchPlaceholder: "Search attempts",
    columnToggle: false,
    emptyMessage: "No attempts yet",
    columns: [
        { key: "at", header: "Last", sortable: true, cell: (at: number) => new Date(at * 1000).toLocaleString() },
        { key: "visitor", header: "Visitor", sortable: true },
        {
            key: "result",
            header: "Result",
            sortable: true,
            cell: (result: string) => Badge({ label: result, variant: result === "signed in" ? "success" : result === "blocked" ? "error" : "warning" }),
        },
        { key: "count", header: "Times", sortable: true },
    ],
});

const heading = (text: string): HTMLHeadingElement => Object.assign(document.createElement("h2"), { textContent: text });

const security = element("security", heading("Blocked now"), blocks, heading("Login attempts"), attempts);

const clients = chartBox("Browsers");
const systems = chartBox("Systems");
const bots = chartBox("Bots");
const visitedDomains = chartBox("Domains");
const endings = chartBox("Domain endings");
const sources = chartBox("Came from");

const people = DataTable({
    label: "Recent visitors",
    rows: [],
    getRowId: (row: Visitor) => row.id,
    searchPlaceholder: "Search visitors, bots, user agents",
    emptyMessage: "No visitors yet",
    columns: [
        { key: "last", header: "Last seen", sortable: true, cell: (at: number) => new Date(at * 1000).toLocaleString() },
        { key: "kind", header: "Kind", sortable: true, cell: (kind: string) => Badge({ label: kind, variant: kind === "bot" ? "warning" : "success" }) },
        { key: "client", header: "Browser or bot", sortable: true },
        { key: "domain", header: "Domain", sortable: true },
        { key: "tld", header: "Ending", sortable: true },
        { key: "from", header: "Came from", sortable: true, cell: (from: string) => from || "direct" },
        { key: "country", header: "Country", sortable: true, cell: (country: string) => country || "–" },
        { key: "agent", header: "User agent", cell: (agent: string) => Object.assign(document.createElement("span"), { className: "long", textContent: agent, title: agent }) },
        { key: "category", header: "Type", sortable: true },
        { key: "system", header: "System", sortable: true },
        { key: "device", header: "Device", sortable: true },
        { key: "language", header: "Language", sortable: true },
        { key: "site", header: "Site", sortable: true },
        { key: "path", header: "Last page", cell: (path: string) => Object.assign(document.createElement("span"), { className: "long", textContent: path, title: path }) },
        { key: "requests", header: "Requests", sortable: true, cell: (requests: number) => short(requests) },
        { key: "visitor", header: "Visitor" },
    ],
});

const audience = element("audience", element("charts", visitedDomains.card, endings.card, sources.card, clients.card, systems.card, bots.card), people);

const slices = (values: string[]): { label: string; value: number }[] => {
    const counts = new Map<string, number>();
    for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1);
    const sorted = [...counts].sort((a, b) => b[1] - a[1]);
    const rest = sorted.slice(LANGUAGES).reduce((sum, [, count]) => sum + count, 0);
    return [...sorted.slice(0, LANGUAGES), ...(rest ? [["more", rest] as const] : [])].map(([label, value]) => ({ label, value }));
};

let visited = "";

const showVisitors = (rows: Visitor[]): void => {
    const next = JSON.stringify(rows);
    if (next === visited) return;
    visited = next;

    people.update({ rows });
    const guests = rows.filter((row) => row.kind === "guest");
    charts?.clients.setData(slices(guests.map((row) => row.client)));
    charts?.systems.setData(slices(guests.map((row) => row.system)));
    charts?.bots.setData(slices(rows.filter((row) => row.kind === "bot").map((row) => row.client)));
    charts?.domains.setData(slices(rows.map((row) => row.domain)));
    charts?.endings.setData(slices(rows.map((row) => row.tld).filter(Boolean)));
    charts?.sources.setData(slices(guests.map((row) => row.from || "direct")));
};

const requestLog = LogViewer({ label: "Requests of all sites", height: 520, maxEntries: 500, follow: true });
let lastEntry = 0;

const showLog = (entries: Entry[]): void => {
    const newest = entries.at(-1)?.id ?? 0;
    if (newest < lastEntry) {
        requestLog.clear();
        lastEntry = 0;
    }
    for (const entry of entries) {
        if (entry.id <= lastEntry) continue;
        requestLog.append({
            time: entry.at * 1000,
            source: entry.site,
            level: entry.status >= 500 ? "error" : entry.status >= 400 ? "warn" : "info",
            message: `${entry.method} ${entry.path} ${entry.status} ${entry.ms}ms ${entry.visitor} ${entry.client}`,
        });
        lastEntry = entry.id;
    }
};

let secured = "";
let shown: Board | null = null;
let charts: { visitors: LineChart; devices: DonutChart; cpu: LineChart; ram: LineChart; languages: DonutChart; clients: DonutChart; systems: DonutChart; bots: DonutChart; domains: DonutChart; endings: DonutChart; sources: DonutChart } | null = null;
let drawn = "";
let cached = "";

const draw = (data: Board): void => {
    if (!charts) return;
    const next = JSON.stringify([data.history, data.online.desktop, data.online.phone, data.online.tablet]);
    if (next === drawn) return;
    drawn = next;

    charts.visitors.setData(data.history.map((sample) => ({ label: clock(sample.at), values: [sample.website, sample.park, sample.bots] })));
    charts.devices.setData([
        { label: "desktop", value: data.online.desktop },
        { label: "phone", value: data.online.phone },
        { label: "tablet", value: data.online.tablet },
    ]);
    charts.cpu.setData(data.history.map((sample) => ({ label: clock(sample.at), value: Number(sample.cpu.toFixed(2)) })));
    charts.ram.setData(data.history.map((sample) => ({ label: clock(sample.at), value: Number(sample.ram.toFixed(1)) })));
};

const set = (stat: ReturnType<typeof Stat>, value: string): void => stat.setValue(value, undefined, undefined);

const showGithub = (data: Github): void => {
    const next = JSON.stringify(data);
    if (next === cached) return;
    cached = next;

    synced.textContent = data.synced ? `Synced ${data.synced}` : "No complete sync yet";
    set(stats.repos, short(data.repos));
    set(stats.stars, short(data.stars));
    set(stats.forks, short(data.forks));
    set(stats.commits, short(data.commits));
    repositories.update({ rows: data.repositories });

    const rest = data.languages.slice(LANGUAGES).reduce((sum, language) => sum + language.bytes, 0);
    const slices = [...data.languages.slice(0, LANGUAGES), ...(rest ? [{ name: "other", bytes: rest }] : [])];
    charts?.languages.setData(slices.map((language) => ({ label: language.name, value: Math.round(language.bytes / 1024) })));
};

const show = (data: Board): void => {
    shown = data;
    set(stats.guests, short(data.online.guests));
    set(stats.website, short(data.online.website));
    set(stats.park, short(data.online.park));
    set(stats.bots, short(data.online.bots));
    set(stats.uptime, data.server.uptime);
    set(stats.cpu, data.server.cpu);
    set(stats.ram, data.server.ram);
    table.update({ rows: data.domains });
    draw(data);
    if (data.github) showGithub(data.github);

    const next = JSON.stringify([data.blocks, data.attempts]);
    if (next !== secured) {
        secured = next;
        blocks.update({ rows: data.blocks });
        attempts.update({ rows: data.attempts });
    }
    showLog(data.log);
    showVisitors(data.visitors);
};

let open = "overview";

if (board) {
    const tabs = Tabs({
        label: "Sections",
        onChange: (id) => {
            open = id;
            requestAnimationFrame(() => Object.values(charts ?? {}).forEach((chart) => chart.restyle()));
            if (id === "console") void ask();
        },
        tabs: [
            { id: "overview", label: "Overview", content: overview },
            { id: "visitors", label: "Visitors", content: audience },
            { id: "domains", label: "Domains", content: table },
            { id: "github", label: "GitHub", content: github },
            { id: "security", label: "Security", content: security },
            { id: "console", label: "Console", content: requestLog },
        ],
    });
    board.append(tabs);

    const theme = () => (document.documentElement.dataset.theme === "dark" ? "dark" : "light");
    const options = { header: false, theme: theme(), animation: { update: 0 } } as const;

    charts = {
        visitors: new LineChart(visitors.box, { ...options, title: "Visitors", series: ["p1mo.dev", "domain park", "bots"] }),
        devices: new DonutChart(devices.box, { ...options, title: "Devices", caption: "online" }),
        cpu: new LineChart(cpu.box, { ...options, title: "CPU %", series: ["CPU %"] }),
        ram: new LineChart(ram.box, { ...options, title: "RAM MiB", series: ["RAM MiB"] }),
        languages: new DonutChart(languages.box, { ...options, title: "Languages KiB", caption: "KiB" }),
        clients: new DonutChart(clients.box, { ...options, title: "Browsers", caption: "guests" }),
        systems: new DonutChart(systems.box, { ...options, title: "Systems", caption: "guests" }),
        bots: new DonutChart(bots.box, { ...options, title: "Bots", caption: "bots" }),
        domains: new DonutChart(visitedDomains.box, { ...options, title: "Domains", caption: "visitors" }),
        endings: new DonutChart(endings.box, { ...options, title: "Domain endings", caption: "visitors" }),
        sources: new DonutChart(sources.box, { ...options, title: "Came from", caption: "guests" }),
    };

    new MutationObserver(() => Object.values(charts ?? {}).forEach((chart) => chart.setTheme(theme())))
        .observe(document.documentElement, { attributeFilter: ["data-theme"] });
}

logout?.append(Button({ label: "Sign out", type: "submit", variant: "outline", size: "sm" }));

let timer = 0;
let asked = 0;

const ask = async (): Promise<void> => {
    clearTimeout(timer);
    const turn = ++asked;
    try {
        const response = await fetch(`/data?range=${range}`, { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(5_000) });
        if (response.status === 401) {
            location.reload();
            return;
        }
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        const data = (await response.json()) as Board;
        if (turn !== asked) return;
        show(data);
        if (state) state.textContent = `updated ${new Date().toLocaleTimeString()}`;
    } catch {
        if (turn !== asked) return;
        if (state) state.textContent = shown ? "connection lost, showing the last numbers" : "no connection";
    }
    if (!document.hidden) timer = window.setTimeout(ask, open === "console" ? LIVE : range === "5m" ? FAST : REST);
};

document.addEventListener("visibilitychange", () => {
    if (!document.hidden) void ask();
    else clearTimeout(timer);
});
void ask();

requestAnimationFrame(() => {
    document.documentElement.dataset.ready = "";
});
