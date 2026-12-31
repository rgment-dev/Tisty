// What each folder of the plugin API may call. A family of calls never calls another.
export const ARROWS = {
  door: ["calls", "asking", "kept"],
  asking: ["kept"],
  calls: ["asking", "kept"],
  kept: [],
  running: ["door", "kept"],
};

export const placeOf = (path) => {
  const [folder, family, ...rest] = path.split("/");
  if (!Object.hasOwn(ARROWS, folder) || family === undefined) return null;
  if (folder !== "calls") return { folder };
  return rest.length > 0 ? { folder, family } : null;
};

export const breakOf = (from, to) => {
  if (from.folder !== to.folder) {
    return ARROWS[from.folder].includes(to.folder) ? null : `${from.folder} -> ${to.folder}`;
  }
  const apart = from.family !== undefined && to.family !== undefined && from.family !== to.family;
  return apart ? `calls/${from.family} -> calls/${to.family}` : null;
};

export const breaksIn = (edges) => {
  const breaks = {};
  for (const { from, to, says } of edges) {
    const pair = breakOf(from, to);
    if (pair) (breaks[pair] ??= new Set()).add(says);
  }
  return Object.fromEntries(Object.entries(breaks).map(([pair, says]) => [pair, [...says].sort()]));
};

export const amissCount = (found, left, what, name) => {
  if (found > left) return [`${found} ${what} (allowed ${left})`];
  if (found < left) return [`${found} ${what} now: lower ${name} from ${left}`];
  return [];
};

export const amissBreaks = (found, left) => [
  ...Object.entries(found)
    .filter(([pair, says]) => says.length > (left[pair] ?? 0))
    .map(([pair, says]) => `${pair} is not allowed, ${says.length} times (allowed ${left[pair] ?? 0}): ${says.join(", ")}`),
  ...Object.entries(left)
    .filter(([pair, allowed]) => (found[pair]?.length ?? 0) < allowed)
    .map(([pair, allowed]) => `${pair} happens ${found[pair]?.length ?? 0} times now: lower its count from ${allowed}`),
];

export const tell = (wrong, right) => {
  if (wrong.length === 0) return console.log(`ok ${right}`);
  for (const one of wrong) console.error(`x  ${one}`);
  process.exitCode = 1;
};
