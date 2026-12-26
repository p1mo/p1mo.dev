export type Period = "day" | "week" | "month" | "all";

export const PERIODS: { value: Period; label: string }[] = [
    { value: "day", label: "Per day" },
    { value: "week", label: "Per week" },
    { value: "month", label: "Per month" },
    { value: "all", label: "All time" },
];

const DAY = 86_400_000;
const WINDOW = { day: 30, week: 26, month: 12 };
const FEWEST = { day: 14, week: 8, month: 6, all: 14 };

const iso = (time: number): string => new Date(time).toISOString().slice(0, 10);

const startOf = (period: Period, time: number): number => {
    const date = new Date(time);
    if (period === "week") return time - ((date.getUTCDay() + 6) % 7) * DAY;
    if (period === "month") return Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1);
    return time;
};

const back = (period: Period, time: number, steps: number): number => {
    if (period === "week") return time - steps * 7 * DAY;
    if (period !== "month") return time - steps * DAY;
    const date = new Date(time);
    return Date.UTC(date.getUTCFullYear(), date.getUTCMonth() - steps, 1);
};

const today = (): number => Date.parse(iso(Date.now()));

export const since = (period: Period): string => (period === "all" ? "" : iso(back(period, startOf(period, today()), WINDOW[period] - 1)));

export const sumSince = <T extends { day: string }>(period: Period, days: T[], value: (day: T) => number): number => {
    const from = since(period);
    return days.reduce((sum, day) => (day.day >= from ? sum + value(day) : sum), 0);
};

export const axisOf = (period: Period, known: string[]) => {
    const last = startOf(period, today());
    const earliest = known.length ? startOf(period, Date.parse([...known].sort()[0]!)) : last;
    const limit = period === "all" ? earliest : Math.max(earliest, Date.parse(since(period)));
    const first = Math.min(limit, back(period, last, FEWEST[period] - 1));

    const keys: string[] = [];
    for (let time = last; time >= first; time = back(period, time, 1)) keys.unshift(iso(time));
    const places = new Map(keys.map((key, index) => [key, index]));

    return {
        labels: keys.map((key) => (period === "month" ? `${key.slice(5, 7)}.${key.slice(2, 4)}` : `${key.slice(8)}.${key.slice(5, 7)}.`)),
        counts: <T extends { day: string }>(days: T[], value: (day: T) => number, before = 0): number[] => {
            const counts = new Array<number>(keys.length).fill(0);
            for (const day of days) {
                const place = places.get(iso(startOf(period, Date.parse(day.day))));
                if (place !== undefined) counts[place]! += value(day);
            }
            if (period !== "all") return counts;
            let sum = before;
            return counts.map((count) => (sum += count));
        },
    };
};
