export const short = (value: number): string => {
  for (const [unit, suffix] of [[1_000_000_000, "B"], [1_000_000, "M"], [1_000, "K"]] as const) {
    if (value < unit) continue;
    const tenths = Math.floor(value / (unit / 10));
    return `${tenths < 100 ? tenths / 10 : Math.floor(tenths / 10)}${suffix}`;
  }
  return String(value);
};
