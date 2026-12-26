import { Badge } from "@vemox/vanilla-ui/badge";
import { Button } from "@vemox/vanilla-ui/button";
import { Card } from "@vemox/vanilla-ui/card";
import { DataTable } from "@vemox/vanilla-ui/data-table";
import { HoldButton } from "@vemox/vanilla-ui/hold-button";
import { LogViewer } from "@vemox/vanilla-ui/log-viewer";
import { Modal } from "@vemox/vanilla-ui/modal";
import { SegmentedControl } from "@vemox/vanilla-ui/segmented-control";
import { Stat } from "@vemox/vanilla-ui/stat";
import { Tabs } from "@vemox/vanilla-ui/tabs";
import { DonutChart, LineChart } from "@vemox/vanilla-charts";

import "@vemox/vanilla-ui/styles/base.css";
import "@vemox/vanilla-ui/badge/styles.css";
import "@vemox/vanilla-ui/button/styles.css";
import "@vemox/vanilla-ui/card/styles.css";
import "@vemox/vanilla-ui/data-table/styles.css";
import "@vemox/vanilla-ui/hold-button/styles.css";
import "@vemox/vanilla-ui/log-viewer/styles.css";
import "@vemox/vanilla-ui/modal/styles.css";
import "@vemox/vanilla-ui/segmented-control/styles.css";
import "@vemox/vanilla-ui/stat/styles.css";
import "@vemox/vanilla-ui/tabs/styles.css";
import "@vemox/vanilla-charts/style.css";

import { axisOf, PERIODS, sumSince, type Period } from "../components/period.ts";
import { short } from "../components/short.ts";
import "../components/icons.ts";
import "./themes.ts";

type Sample = { at: number; website: number; park: number; bots: number; cpu: number; ram: number; rx: number; tx: number; disk: number; db: number; system_cpu: number; system_ram: number; disk_read: number; disk_write: number };
type Level = "ok" | "warn" | "critical";
type System = {
    net_in: string;
    net_out: string;
    disk_used: string;
    disk_total: string;
    disk_level: Level;
    database: string;
    database_limit: string;
    database_level: Level;
    forecast: Forecast;
    disk_read: string;
    disk_write: string;
    cpu: string;
    ram: string;
    swap: string;
    load: string;
    uptime: string;
};
type Forecast = { measured: number; per_day: number; seconds: number | null };
type Stored = { name: string; label: string; rows: number; bytes: number; oldest: string | null; newest: string | null };
type Storage = { total: number; kinds: Stored[] };
type Cleaned = { rows: number; kinds: { name: string; rows: number }[] };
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
    domains: string[];
    visits: number;
    requests: number;
    first: number;
    last: number;
};
type Hit = { at: number; domain: string; path: string };
type Detail = Visitor & { hits: Hit[] };
type Package = {
    registry: string;
    name: string;
    version: string;
    description: string;
    total: number;
    days: { day: string; downloads: number }[];
};
type Listed = Package & { shown: number };
type RepoDay = { day: string; clones: number; cloners: number; views: number; visitors: number };
type Referrer = { referrer: string; count: number; uniques: number };
type Access = { owner: string; variable: string; token: boolean; repos: number; readable: number; problem: string };
type RepoTraffic = { owners: Access[]; repos: { repo: string; days: RepoDay[] }[]; referrers: Referrer[] };
type Cloned = { repo: string; clones: number; cloners: number; views: number; visitors: number };
type Traffic = { step: number; hosts: string[]; points: { at: number; counts: [number, number][] }[] };
type Board = {
    system: System;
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
const COUNTED = [
    { value: "all", label: "All" },
    { value: "guests", label: "Guests" },
    { value: "bots", label: "Bots" },
];
const SHOWN = [
    { value: "everyone", label: "Everyone" },
    { value: "guests", label: "Repeat guests" },
    { value: "bots", label: "Repeat bots" },
];
const DAY = 86_400;
const MEASURED = 6 * 60 * 60;
const SOON = 14 * DAY;
const AGES = [
    { value: "7", label: "> 7 days" },
    { value: "30", label: "> 30 days" },
    { value: "90", label: "> 90 days" },
    { value: "365", label: "> 1 year" },
    { value: "0", label: "Everything" },
    { value: "custom", label: "Custom" },
];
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

const heading = (text: string): HTMLHeadingElement => Object.assign(document.createElement("h2"), { textContent: text });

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
    netIn: Stat({ label: "Network in", value: "–" }),
    netOut: Stat({ label: "Network out", value: "–" }),
    disk: Stat({ label: "Disk used", value: "–" }),
    database: Stat({ label: "Database size", value: "–" }),
    read: Stat({ label: "Disk read", value: "–" }),
    written: Stat({ label: "Disk write", value: "–" }),
    serverCpu: Stat({ label: "CPU", value: "–" }),
    serverRam: Stat({ label: "RAM", value: "–" }),
    swap: Stat({ label: "Swap", value: "–" }),
    load: Stat({ label: "Load 1, 5, 15 min", value: "–" }),
    serverUptime: Stat({ label: "Uptime", value: "–" }),
    growth: Stat({ label: "Growth per day", value: "–" }),
    full: Stat({ label: "Limit reached in", value: "–" }),
    fullOn: Stat({ label: "Limit reached on", value: "–" }),
    repos: Stat({ label: "Repositories", value: "–" }),
    stars: Stat({ label: "Stars", value: "–" }),
    forks: Stat({ label: "Forks", value: "–" }),
    commits: Stat({ label: "Commits", value: "–" }),
    packages: Stat({ label: "Packages", value: "–" }),
    downloads: Stat({ label: "Downloads", value: "–" }),
    ranged: Stat({ label: "In range", value: "–" }),
    clones: Stat({ label: "Clones", value: "–" }),
    cloners: Stat({ label: "Unique clones", value: "–" }),
    views: Stat({ label: "Views", value: "–" }),
    viewers: Stat({ label: "Unique visitors", value: "–" }),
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
const processDisk = chartBox("Disk KiB/s");
const serverCpu = chartBox("CPU %");
const serverRam = chartBox("RAM GiB");
const network = chartBox("Network KiB/s", "wide");
const disk = chartBox("Disk GiB", "wide");
const databaseSize = chartBox("Database MiB", "full");

const rangeControls: ReturnType<typeof SegmentedControl>[] = [];

const rangeControl = (): ReturnType<typeof SegmentedControl> => {
    const control = SegmentedControl({
        options: RANGES,
        defaultValue: range,
        size: "sm",
        onChange: (value) => {
            range = value;
            try {
                localStorage.setItem("stats-range", value);
            } catch {}
            for (const other of rangeControls) other.setValue(value);
            void ask();
        },
    });
    control.setAttribute("aria-label", "Time range of the charts");
    rangeControls.push(control);
    return control;
};

const overview = element(
    "overview",
    element("figures", stats.guests, stats.website, stats.park, stats.bots, stats.uptime),
    element("range", rangeControl()),
    element("charts", visitors.card, devices.card),
);

const input = (type: string, name: string): HTMLInputElement => Object.assign(document.createElement("input"), { type, name });

const labelled = (text: string, control: HTMLInputElement): HTMLLabelElement => {
    const label = document.createElement("label");
    label.append(text, control);
    return label;
};

const bytes = (value: number): string => {
    const units = ["B", "KiB", "MiB", "GiB", "TiB"];
    const unit = value < 1024 ? 0 : Math.min(Math.floor(Math.log2(value) / 10), units.length - 1);
    return `${unit ? (value / 1024 ** unit).toFixed(1) : value} ${units[unit]}`;
};

const duration = (seconds: number): string => {
    const days = seconds / DAY;
    if (days < 2) return `${Math.max(1, Math.round(seconds / 3600))} hours`;
    if (days < 60) return `${Math.round(days)} days`;
    if (days < 730) return `${Math.round(days / 30)} months`;
    return days < 3650 ? `${Math.round(days / 365)} years` : "over 10 years";
};

const note = (): HTMLParagraphElement => Object.assign(document.createElement("p"), { className: "synced" });

const usage = element("usage");
usage.setAttribute("aria-hidden", "true");
const kinds = element("kinds");
const from = input("date", "from");
const to = input("date", "to");
const dates = element("dates", labelled("From (empty: the beginning)", from), labelled("Up to and including", to));
dates.hidden = true;
const outcome = note();
outcome.setAttribute("role", "status");
const confirm = element("confirm");

let age = "30";
let stored: Storage = { total: 0, kinds: [] };
let matched = new Map<string, number>();
let previewed = 0;

const boxes = (): HTMLInputElement[] => [...kinds.querySelectorAll<HTMLInputElement>("input")];

const chosen = (): string[] => boxes().filter((box) => box.checked).map((box) => box.value);

const dayBefore = (days: number): string => new Date(Date.now() - days * DAY * 1000).toISOString().slice(0, 10);

const span = (): { from: string; to: string } => (age === "custom" ? { from: from.value, to: to.value } : { from: "", to: dayBefore(Number(age)) });

const remove = (names: string[], confirmed: boolean): Promise<Response> =>
    fetch("/database", {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify({ ...span(), kinds: names, confirm: confirmed }),
    });

const summarize = (): void => {
    let rows = 0;
    let size = 0;
    for (const kind of stored.kinds) {
        const found = matched.get(kind.name);
        const line = kinds.querySelector<HTMLElement>(`[data-kind="${kind.name}"] .matched`);
        if (line) line.textContent = found === undefined ? "" : `${short(found)} rows in this range`;
        if (!chosen().includes(kind.name) || !found) continue;
        rows += found;
        size += (kind.bytes * found) / kind.rows;
    }

    confirm.replaceChildren();
    if (!matched.size) return;
    if (!chosen().length) {
        outcome.textContent = "Choose what to delete";
        return;
    }
    outcome.textContent = rows ? `${rows} rows, about ${bytes(Math.round(size))}, will be deleted for good` : "Nothing stored in this range";
    if (rows) confirm.append(HoldButton({ label: `Hold to delete ${rows} rows`, onConfirm: () => void clean() }));
};

const preview = async (): Promise<void> => {
    const turn = ++previewed;
    matched = new Map();
    confirm.replaceChildren();
    if (age === "custom" && !to.value) {
        outcome.textContent = "Pick an end date";
        summarize();
        return;
    }
    const response = await remove(stored.kinds.map((kind) => kind.name), false);
    if (turn !== previewed) return;
    if (!response.ok) {
        outcome.textContent = response.status === 400 ? "Pick an end date that is not before the start date" : `Failed with HTTP ${response.status}`;
        summarize();
        return;
    }
    const found = (await response.json()) as Cleaned;
    if (turn !== previewed) return;
    matched = new Map(found.kinds.map((kind) => [kind.name, kind.rows]));
    summarize();
};

const clean = async (): Promise<void> => {
    const before = stored.total;
    const response = await remove(chosen(), true);
    confirm.replaceChildren();
    if (!response.ok) {
        outcome.textContent = `Failed with HTTP ${response.status}`;
        return;
    }
    const { rows } = (await response.json()) as Cleaned;
    for (const box of boxes()) box.checked = false;
    await showStored();
    outcome.textContent = `Deleted ${rows} rows, freed ${bytes(Math.max(0, before - stored.total))}`;
    void ask();
};

const slice = (name: string, size: number): HTMLElement => {
    const part = document.createElement("i");
    part.dataset.kind = name;
    part.style.setProperty("--p", String(stored.total ? size / stored.total : 0));
    return part;
};

const kindCard = (kind: Stored, picked: boolean): HTMLLabelElement => {
    const card = document.createElement("label");
    card.dataset.kind = kind.name;
    const box = input("checkbox", "kind");
    box.value = kind.name;
    box.checked = picked;
    const line = (className: string, textContent: string): HTMLSpanElement => Object.assign(document.createElement("span"), { className, textContent });
    card.append(
        box,
        line("name", kind.label),
        line("size", `${bytes(kind.bytes)}, ${short(kind.rows)} rows`),
        line("period", kind.oldest ? `${kind.oldest} to ${kind.newest}` : "empty"),
        line("matched", ""),
    );
    return card;
};

const showStored = async (): Promise<void> => {
    const response = await fetch("/database", { headers: { Accept: "application/json" } });
    if (!response.ok) return;
    stored = (await response.json()) as Storage;
    const picked = chosen();
    const known = stored.kinds.reduce((sum, kind) => sum + kind.bytes, 0);
    usage.replaceChildren(...stored.kinds.map((kind) => slice(kind.name, kind.bytes)), slice("other", Math.max(0, stored.total - known)));
    kinds.replaceChildren(...stored.kinds.map((kind) => kindCard(kind, picked.includes(kind.name))));
    await preview();
};

const ages = SegmentedControl({
    options: AGES,
    defaultValue: age,
    size: "sm",
    onChange: (value) => {
        age = value;
        dates.hidden = value !== "custom";
        void preview();
    },
});
ages.setAttribute("aria-label", "How old the deleted data has to be");

kinds.addEventListener("change", summarize);
dates.addEventListener("change", () => void preview());

const cleanup = element("cleanup", usage, kinds, element("range", ages), dates, outcome, confirm);

const growth = note();

for (const stat of [stats.serverRam, stats.swap, stats.load, stats.disk, stats.database]) stat.classList.add("broad");

const system = element(
    "system",
    element("range", rangeControl()),
    heading("p1mo process"),
    element("figures", stats.cpu, stats.ram, stats.read, stats.written),
    element("charts", cpu.card, ram.card, processDisk.card),
    heading("Whole server"),
    element("figures", stats.serverCpu, stats.serverRam, stats.swap, stats.load, stats.netIn, stats.netOut, stats.disk, stats.serverUptime),
    element("charts", network.card, serverCpu.card, serverRam.card, disk.card),
    heading("Database"),
    element("figures", stats.database, stats.growth, stats.full, stats.fullOn),
    growth,
    element("charts", databaseSize.card),
    heading("Delete old data"),
    cleanup,
);

const alarm = element("alarm");
alarm.setAttribute("role", "alert");

let warned = "";

const showSystem = (data: System): void => {
    set(stats.netIn, data.net_in);
    set(stats.netOut, data.net_out);
    set(stats.disk, `${data.disk_used} / ${data.disk_total}`);
    set(stats.database, `${data.database} / ${data.database_limit}`);
    set(stats.read, data.disk_read);
    set(stats.written, data.disk_write);
    set(stats.serverCpu, data.cpu);
    set(stats.serverRam, data.ram);
    set(stats.swap, data.swap);
    set(stats.load, data.load);
    set(stats.serverUptime, data.uptime);

    const { measured, per_day, seconds } = data.forecast;
    const known = seconds === 0 || measured >= MEASURED;
    set(stats.growth, known ? bytes(per_day) : "–");
    set(stats.full, seconds === 0 ? "reached" : !known ? "measuring" : seconds === null ? "not growing" : duration(seconds));
    growth.textContent = !known
        ? `An estimate needs ${duration(MEASURED)} of history.`
        : `From the growth of the last ${duration(measured)}. Server samples are dropped after 30 days, so early estimates run short.`;
    set(stats.fullOn, known && seconds ? new Date(Date.now() + seconds * 1000).toLocaleDateString() : "–");
    const soon = known && seconds !== null && seconds < SOON && data.database_level === "ok";

    const next = JSON.stringify([data.database_level, data.disk_level, soon]);
    if (next === warned) return;
    warned = next;

    const messages: [Level, string][] = [
        [data.database_level, data.database_level === "critical" ? "The database is over its size limit. Delete old data on the System tab." : "The database is close to its size limit. Delete old data on the System tab."],
        [soon ? "warn" : "ok", "The database reaches its size limit within two weeks. Delete old data on the System tab."],
        [data.disk_level, data.disk_level === "critical" ? "The disk is almost full." : "The disk is filling up."],
    ];
    alarm.replaceChildren(...messages.filter(([level]) => level !== "ok").map(([level, message]) => {
        const line = Object.assign(document.createElement("p"), { textContent: message });
        line.dataset.level = level;
        return line;
    }));
};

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

let counted = "all";

const countedControl = SegmentedControl({
    options: COUNTED,
    defaultValue: counted,
    size: "sm",
    onChange: (value) => {
        counted = value;
        if (traffic) showTraffic(traffic);
    },
});
countedControl.setAttribute("aria-label", "Whose requests the charts count");

const trafficCharts = element("traffic");
const domainsTab = element("domains", element("range", countedControl, rangeControl()), trafficCharts, table);

let traffic: Traffic | null = null;
let trafficDrawn = "";
const domainCharts = new Map<string, { chart: LineChart; hosts: number[] }>();

const rootOf = (host: string): string => (host === "other" ? "other" : host.split(".").slice(-2).join("."));

const showTraffic = (data: Traffic): void => {
    traffic = data;
    const next = JSON.stringify([data, counted]);
    if (next === trafficDrawn) return;
    trafficDrawn = next;

    if (!domainCharts.size) {
        const roots = new Map<string, { host: string; index: number }[]>();
        data.hosts.forEach((host, index) => {
            const root = rootOf(host);
            roots.set(root, [...(roots.get(root) ?? []), { host, index }]);
        });
        for (const [root, hosts] of roots) {
            const title = root === "other" ? "Other hosts" : root;
            const { card, box } = chartBox(title);
            trafficCharts.append(card);
            domainCharts.set(root, {
                hosts: hosts.map(({ index }) => index),
                chart: new LineChart(box, { header: false, theme: theme(), animation: { update: 0 }, title, series: hosts.map(({ host }) => host) }),
            });
        }
    }

    const value = ([guests, bots]: [number, number]): number => (counted === "guests" ? guests : counted === "bots" ? bots : guests + bots);
    for (const { chart, hosts } of domainCharts.values()) {
        chart.setData(data.points.map((point) => ({ label: clock(point.at), values: hosts.map((index) => value(point.counts[index]!)) })));
    }
};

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

const storedPeriod = (): Period => {
    try {
        const stored = localStorage.getItem("stats-period");
        return PERIODS.find((option) => option.value === stored)?.value ?? "day";
    } catch {
        return "day";
    }
};

let period = storedPeriod();

const periodControls: ReturnType<typeof SegmentedControl>[] = [];

const periodControl = (): ReturnType<typeof SegmentedControl> => {
    const control = SegmentedControl({
        options: PERIODS,
        defaultValue: period,
        size: "sm",
        onChange: (value) => {
            period = value as Period;
            try {
                localStorage.setItem("stats-period", value);
            } catch {}
            for (const other of periodControls) other.setValue(value);
            if (fetched) showPackages(fetched);
            if (measured) showRepoTraffic(measured);
        },
    });
    control.setAttribute("aria-label", "Time range of the downloads and repository traffic");
    periodControls.push(control);
    return control;
};

const synced = note();
synced.textContent = "Nothing cached yet";

const languages = chartBox("Languages KiB");

const LINES = 7;

type Line = { name: string; values: number[] };
type Drawn = { chart: LineChart; names: string; card: HTMLElement };

const lineCharts = new Map<string, Drawn>();

const drawLines = (into: HTMLElement, key: string, title: string, labels: string[], lines: Line[]): void => {
    const names = lines.map((line) => line.name);
    let drawing = lineCharts.get(key);
    if (drawing?.names !== names.join()) {
        const { card, box } = chartBox(title);
        if (drawing) {
            drawing.chart.destroy();
            drawing.card.replaceWith(card);
        } else {
            into.append(card);
        }
        drawing = { card, names: names.join(), chart: new LineChart(box, { header: false, theme: theme(), animation: { update: 0 }, title, series: names }) };
        lineCharts.set(key, drawing);
    }
    drawing.chart.setData(labels.map((label, index) => ({ label, values: lines.map((line) => line.values[index]!) })));
};

const largest = <T>(rows: T[], size: (row: T) => number, name: (row: T) => string): { name: string; rows: T[] }[] => {
    const sorted = [...rows].sort((a, b) => size(b) - size(a) || name(a).localeCompare(name(b)));
    const alone = sorted.length > LINES ? LINES - 1 : sorted.length;
    const lines = sorted.slice(0, alone).map((row) => ({ name: name(row), rows: [row] }));
    return alone < sorted.length ? [...lines, { name: "other", rows: sorted.slice(alone) }] : lines;
};

const link = (href: string, text: string, title = ""): HTMLAnchorElement =>
    Object.assign(document.createElement("a"), { href, textContent: text, title, rel: "noreferrer", target: "_blank" });

const cloned = DataTable({
    label: "Traffic by repository",
    rows: [],
    getRowId: (row: Cloned) => row.repo,
    searchPlaceholder: "Search repositories",
    columnToggle: false,
    emptyMessage: "No traffic yet",
    columns: [
        { key: "repo", header: "Repository", sortable: true, cell: (repo: string) => link(`https://github.com/${repo}/graphs/traffic`, repo) },
        { key: "clones", header: "Clones", sortable: true, cell: (clones: number) => short(clones) },
        { key: "cloners", header: "Unique clones", sortable: true, cell: (cloners: number) => short(cloners) },
        { key: "views", header: "Views", sortable: true, cell: (views: number) => short(views) },
        { key: "visitors", header: "Unique visitors", sortable: true, cell: (visitors: number) => short(visitors) },
    ],
});

const referred = DataTable({
    label: "Referrers of the last 14 days",
    rows: [],
    getRowId: (row: Referrer) => row.referrer,
    searchable: false,
    columnToggle: false,
    emptyMessage: "No referrers yet",
    columns: [
        { key: "referrer", header: "Referrer", sortable: true },
        { key: "count", header: "Views", sortable: true, cell: (count: number) => short(count) },
        { key: "uniques", header: "Unique visitors", sortable: true, cell: (uniques: number) => short(uniques) },
    ],
});

const access = DataTable({
    label: "Traffic access by owner",
    rows: [],
    getRowId: (row: Access) => row.owner,
    searchable: false,
    columnToggle: false,
    emptyMessage: "Waiting for the first GitHub sync",
    columns: [
        { key: "owner", header: "Owner", sortable: true },
        { key: "readable", header: "Readable", cell: (readable: number, row: Access) => Badge({ label: `${readable} of ${row.repos}`, variant: readable === row.repos ? "success" : readable ? "warning" : "error" }) },
        { key: "variable", header: "Env variable", cell: (variable: string, row: Access) => (row.token ? variable : `${variable} (not set)`) },
        { key: "problem", header: "Problem", cell: (problem: string) => problem || "–" },
    ],
});

const measuring = note();
const repoCharts = element("traffic");
const repoTraffic = element(
    "repo-traffic",
    element("range", periodControl()),
    measuring,
    element("figures", stats.clones, stats.cloners, stats.views, stats.viewers),
    repoCharts,
    cloned,
    heading("Referrers, last 14 days"),
    referred,
    heading("Token access by owner"),
    access,
);

const github = element(
    "github",
    synced,
    element("figures", stats.repos, stats.stars, stats.forks, stats.commits),
    repoTraffic,
    languages.card,
    repositories,
);

let measured: RepoTraffic | null = null;
let measuredDrawn = "";

const showRepoTraffic = (data: RepoTraffic): void => {
    measured = data;
    const next = JSON.stringify([data, period]);
    if (next === measuredDrawn) return;
    measuredDrawn = next;

    const missing = data.owners.filter((owner) => owner.readable < owner.repos).map((owner) => owner.owner);
    measuring.textContent = missing.length
        ? `Traffic is missing for ${missing.join(", ")}, see token access by owner below.`
        : "GitHub keeps 14 days, older days are the ones saved here. Unique numbers are counted per day and added up.";
    access.update({ rows: data.owners });

    const rows = data.repos.map(({ repo, days }) => ({
        repo,
        clones: sumSince(period, days, (day) => day.clones),
        cloners: sumSince(period, days, (day) => day.cloners),
        views: sumSince(period, days, (day) => day.views),
        visitors: sumSince(period, days, (day) => day.visitors),
    }));
    cloned.update({ rows });
    referred.update({ rows: data.referrers });

    const total = (key: keyof Omit<Cloned, "repo">): string => short(rows.reduce((sum, row) => sum + row[key], 0));
    set(stats.clones, total("clones"));
    set(stats.cloners, total("cloners"));
    set(stats.views, total("views"));
    set(stats.viewers, total("visitors"));

    const days = data.repos.flatMap((repo) => repo.days);
    const axis = axisOf(period, days.map((day) => day.day));
    drawLines(repoCharts, "clones", "Clones", axis.labels, [
        { name: "clones", values: axis.counts(days, (day) => day.clones) },
        { name: "unique clones", values: axis.counts(days, (day) => day.cloners) },
    ]);
    drawLines(repoCharts, "views", "Views", axis.labels, [
        { name: "views", values: axis.counts(days, (day) => day.views) },
        { name: "unique visitors", values: axis.counts(days, (day) => day.visitors) },
    ]);

    if (!data.repos.length) return;
    const lines = largest(data.repos, ({ days }) => sumSince(period, days, (day) => day.clones), (row) => row.repo);
    drawLines(repoCharts, "repos", "Clones by repository", axis.labels, lines.map((line) => ({
        name: line.name,
        values: axis.counts(line.rows.flatMap((row) => row.days), (day) => day.clones),
    })));
};

const REGISTRIES: Record<string, { title: string; url: (name: string) => string }> = {
    crates: { title: "crates.io", url: (name) => `https://crates.io/crates/${name}` },
    npm: { title: "npm", url: (name) => `https://www.npmjs.com/package/${name}` },
    jsr: { title: "JSR", url: (name) => `https://jsr.io/${name}` },
};

const published = DataTable({
    label: "Published packages",
    rows: [],
    getRowId: (row: Listed) => `${row.registry}/${row.name}`,
    searchPlaceholder: "Search packages",
    columnToggle: false,
    emptyMessage: "Nothing synced yet",
    columns: [
        { key: "name", header: "Package", sortable: true, cell: (name: string, row: Listed) => link(REGISTRIES[row.registry]!.url(name), name, row.description) },
        { key: "registry", header: "Registry", sortable: true, cell: (registry: string) => Badge({ label: REGISTRIES[registry]!.title, variant: "neutral" }) },
        { key: "version", header: "Version" },
        { key: "shown", header: "In range", sortable: true, cell: (shown: number) => short(shown) },
        { key: "total", header: "All time", sortable: true, cell: (total: number) => short(total) },
    ],
});

const counting = note();
counting.textContent = "All time: crates.io since publishing, npm the last year, JSR from the first sync on";

const registryCharts = element("traffic");
const packagesTab = element(
    "packages",
    element("range", periodControl()),
    counting,
    element("figures", stats.packages, stats.downloads, stats.ranged),
    registryCharts,
    published,
);

let fetched: Package[] | null = null;
let listed = "";

const shownOf = (row: Package): number => (period === "all" ? row.total : sumSince(period, row.days, (day) => day.downloads));

const uncounted = (rows: Package[]): number => rows.reduce((sum, row) => sum + Math.max(0, row.total - row.days.reduce((days, day) => days + day.downloads, 0)), 0);

const showPackages = (data: Package[]): void => {
    fetched = data;
    const next = JSON.stringify([data, period]);
    if (next === listed) return;
    listed = next;

    const rows = data.map((row) => ({ ...row, shown: shownOf(row) }));
    published.update({ rows });
    set(stats.packages, short(rows.length));
    set(stats.downloads, short(rows.reduce((sum, row) => sum + row.total, 0)));
    set(stats.ranged, short(rows.reduce((sum, row) => sum + row.shown, 0)));

    for (const [registry, { title }] of Object.entries(REGISTRIES)) {
        const packages = rows.filter((row) => row.registry === registry);
        if (!packages.length) continue;
        const axis = axisOf(period, packages.flatMap((row) => row.days.map((day) => day.day)));
        const lines = largest(packages, (row) => row.shown, (row) => row.name);
        drawLines(registryCharts, registry, `${title} downloads`, axis.labels, lines.map((line) => ({
            name: line.name,
            values: axis.counts(line.rows.flatMap((row) => row.days), (day) => day.downloads, uncounted(line.rows)),
        })));
    }
};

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

const security = element("security", heading("Blocked now"), blocks, heading("Login attempts"), attempts);

const clients = chartBox("Browsers");
const systems = chartBox("Systems");
const bots = chartBox("Bots");
const visitedDomains = chartBox("Domains");
const endings = chartBox("Domain endings");
const sources = chartBox("Came from");

const facts = (detail: Detail): HTMLDListElement => {
    const list = document.createElement("dl");
    list.className = "facts";
    const rows: [string, string][] = [
        ["Visitor", detail.visitor],
        ["Kind", `${detail.kind}, ${detail.category}`],
        ["Browser or bot", detail.client],
        ["System", `${detail.system}, ${detail.device}`],
        ["Language", detail.language || "–"],
        ["Country", detail.country || "–"],
        ["Came from", detail.from || "direct"],
        ["Domains", detail.domains.join(", ") || "–"],
        ["Visits", `${detail.visits} (${detail.requests} requests)`],
        ["First seen", new Date(detail.first * 1000).toLocaleString()],
        ["Last seen", new Date(detail.last * 1000).toLocaleString()],
        ["User agent", detail.agent || "–"],
    ];
    for (const [name, value] of rows) {
        list.append(
            Object.assign(document.createElement("dt"), { textContent: name }),
            Object.assign(document.createElement("dd"), { textContent: value }),
        );
    }
    return list;
};

const pages = (hits: Hit[]): HTMLUListElement => {
    const list = document.createElement("ul");
    list.className = "pages";
    for (const hit of hits.slice(-20).reverse()) {
        list.append(Object.assign(document.createElement("li"), { textContent: `${new Date(hit.at * 1000).toLocaleTimeString()}  ${hit.domain}${hit.path}` }));
    }
    return list;
};

let detailChart: LineChart | null = null;

const detailModal = Modal({
    title: "Visitor",
    size: "lg",
    onClose: () => {
        detailChart?.destroy();
        detailChart = null;
    },
});

const timeline = (box: HTMLElement, detail: Detail): void => {
    const last = detail.hits.at(-1)!.at;
    const span = last - detail.hits[0]!.at;
    const step = Math.max(60, Math.ceil((span + 1) / 24));
    const counts = new Array<number>(Math.max(12, Math.floor(span / step) + 1)).fill(0);
    for (const hit of detail.hits) counts[counts.length - 1 - Math.floor((last - hit.at) / step)]! += 1;

    detailChart = new LineChart(box, { header: false, theme: theme(), animation: { update: 0 }, title: "Requests", series: ["requests"] });
    detailChart.setData(counts.map((value, index) => {
        const date = new Date((last - (counts.length - 1 - index) * step) * 1000);
        const label = span > 86_400 ? date.toLocaleDateString([], { day: "2-digit", month: "2-digit" }) : date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
        return { label, value };
    }));
};

const openVisitor = async (id: number): Promise<void> => {
    const response = await fetch(`/visitor?id=${id}`, { headers: { Accept: "application/json" } });
    if (!response.ok) return;
    const detail = (await response.json()) as Detail;

    const box = element("chart");
    const content = element("detail", facts(detail), ...(detail.hits.length > 1 ? [box] : []), pages(detail.hits));
    detailChart?.destroy();
    detailChart = null;
    detailModal.setContent(content);
    detailModal.open();
    if (detail.hits.length > 1) requestAnimationFrame(() => timeline(box, detail));
};

let filter = "everyone";
let everyone: Visitor[] = [];

const filtered = (): Visitor[] => everyone.filter((row) => filter === "everyone" || (row.requests > 1 && row.kind === (filter === "bots" ? "bot" : "guest")));

const filterControl = SegmentedControl({
    options: SHOWN,
    defaultValue: filter,
    size: "sm",
    onChange: (value) => {
        filter = value;
        people.update({ rows: filtered() });
    },
});
filterControl.setAttribute("aria-label", "Which visitors the table shows");

const people = DataTable({
    label: "Recent visitors",
    rows: [],
    getRowId: (row: Visitor) => row.id,
    searchPlaceholder: "Search visitors, bots, user agents",
    emptyMessage: "No visitors yet",
    onRowRender: (tr: HTMLTableRowElement, row: Visitor) => {
        tr.classList.add("opens");
        tr.tabIndex = 0;
        tr.onclick = () => void openVisitor(row.id);
        tr.onkeydown = (event) => {
            if (event.key === "Enter") void openVisitor(row.id);
        };
    },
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
        { key: "visits", header: "Visits", sortable: true },
        { key: "requests", header: "Requests", sortable: true, cell: (requests: number) => short(requests) },
        { key: "visitor", header: "Visitor" },
    ],
});

const audience = element("audience", element("charts", visitedDomains.card, endings.card, sources.card, clients.card, systems.card, bots.card), element("range", filterControl), people);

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

    everyone = rows;
    people.update({ rows: filtered() });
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
let charts: { visitors: LineChart; devices: DonutChart; cpu: LineChart; ram: LineChart; processDisk: LineChart; serverCpu: LineChart; serverRam: LineChart; network: LineChart; disk: LineChart; database: LineChart; languages: DonutChart; clients: DonutChart; systems: DonutChart; bots: DonutChart; domains: DonutChart; endings: DonutChart; sources: DonutChart } | null = null;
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
    const machine = data.history.filter((sample) => sample.system_ram > 0);
    charts.processDisk.setData(machine.map((sample) => ({ label: clock(sample.at), values: [Number(sample.disk_read.toFixed(1)), Number(sample.disk_write.toFixed(1))] })));
    charts.serverCpu.setData(machine.map((sample) => ({ label: clock(sample.at), value: Number(sample.system_cpu.toFixed(2)) })));
    charts.serverRam.setData(machine.map((sample) => ({ label: clock(sample.at), value: Number((sample.system_ram / 1024).toFixed(2)) })));
    charts.network.setData(data.history.map((sample) => ({ label: clock(sample.at), values: [Number(sample.rx.toFixed(1)), Number(sample.tx.toFixed(1))] })));
    charts.disk.setData(data.history.filter((sample) => sample.disk > 0).map((sample) => ({ label: clock(sample.at), value: Number(sample.disk.toFixed(2)) })));
    charts.database.setData(data.history.filter((sample) => sample.db > 0).map((sample) => ({ label: clock(sample.at), value: Number(sample.db.toFixed(2)) })));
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
    showSystem(data.system);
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

const theme = () => (document.documentElement.dataset.theme === "dark" ? "dark" : "light");

if (board) {
    const tabs = Tabs({
        label: "Sections",
        onChange: (id) => {
            open = id;
            requestAnimationFrame(() => Object.values(charts ?? {}).forEach((chart) => chart.restyle()));
            if (id === "system") void showStored();
            if (id === "console" || id === "domains" || id === "github" || id === "packages") void ask();
        },
        tabs: [
            { id: "overview", label: "Overview", content: overview },
            { id: "visitors", label: "Visitors", content: audience },
            { id: "domains", label: "Domains", content: domainsTab },
            { id: "github", label: "GitHub", content: github },
            { id: "packages", label: "Packages", content: packagesTab },
            { id: "system", label: "System", content: system },
            { id: "security", label: "Security", content: security },
            { id: "console", label: "Console", content: requestLog },
        ],
    });
    board.append(alarm, tabs, detailModal);

    const options = { header: false, theme: theme(), animation: { update: 0 } } as const;

    charts = {
        visitors: new LineChart(visitors.box, { ...options, title: "Visitors", series: ["p1mo.dev", "domain park", "bots"] }),
        devices: new DonutChart(devices.box, { ...options, title: "Devices", caption: "online" }),
        cpu: new LineChart(cpu.box, { ...options, title: "CPU %", series: ["CPU %"] }),
        ram: new LineChart(ram.box, { ...options, title: "RAM MiB", series: ["RAM MiB"] }),
        processDisk: new LineChart(processDisk.box, { ...options, title: "Disk KiB/s", series: ["read", "write"] }),
        serverCpu: new LineChart(serverCpu.box, { ...options, title: "CPU %", series: ["CPU %"] }),
        serverRam: new LineChart(serverRam.box, { ...options, title: "RAM GiB", series: ["RAM GiB"] }),
        network: new LineChart(network.box, { ...options, title: "Network KiB/s", series: ["in", "out"] }),
        disk: new LineChart(disk.box, { ...options, title: "Disk GiB", series: ["Disk GiB"] }),
        database: new LineChart(databaseSize.box, { ...options, title: "Database MiB", series: ["Database MiB"] }),
        languages: new DonutChart(languages.box, { ...options, title: "Languages KiB", caption: "KiB" }),
        clients: new DonutChart(clients.box, { ...options, title: "Browsers", caption: "guests" }),
        systems: new DonutChart(systems.box, { ...options, title: "Systems", caption: "guests" }),
        bots: new DonutChart(bots.box, { ...options, title: "Bots", caption: "bots" }),
        domains: new DonutChart(visitedDomains.box, { ...options, title: "Domains", caption: "visitors" }),
        endings: new DonutChart(endings.box, { ...options, title: "Domain endings", caption: "visitors" }),
        sources: new DonutChart(sources.box, { ...options, title: "Came from", caption: "guests" }),
    };

    new MutationObserver(() => [...Object.values(charts ?? {}), ...[...domainCharts.values(), ...lineCharts.values()].map(({ chart }) => chart)].forEach((chart) => chart.setTheme(theme())))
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
        if (open === "domains") {
            const visits = await fetch(`/traffic?range=${range}`, { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(5_000) });
            if (!visits.ok) throw new Error(`HTTP ${visits.status}`);
            const counts = (await visits.json()) as Traffic;
            if (turn !== asked) return;
            showTraffic(counts);
        }
        if (open === "github") {
            const found = await fetch("/repos", { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(5_000) });
            if (!found.ok) throw new Error(`HTTP ${found.status}`);
            const repos = (await found.json()) as RepoTraffic;
            if (turn !== asked) return;
            showRepoTraffic(repos);
        }
        if (open === "packages") {
            const found = await fetch("/packages", { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(5_000) });
            if (!found.ok) throw new Error(`HTTP ${found.status}`);
            const packages = (await found.json()) as Package[];
            if (turn !== asked) return;
            showPackages(packages);
        }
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
