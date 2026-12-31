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

const fails = (says) => ({ says, fails: true });
// Moves that land side by side would all clash on one number, so a smaller count only tells.
const tells = (says) => ({ says, fails: false });

export const amissCount = (found, left, what, name) => {
  if (found > left) return [fails(`${found} ${what} (allowed ${left})`)];
  if (found < left) return [tells(`${found} ${what} now: lower ${name} from ${left}`)];
  return [];
};

export const amissBreaks = (found, left) => [
  ...Object.entries(found)
    .filter(([pair, says]) => says.length > (left[pair] ?? 0))
    .map(([pair, says]) =>
      fails(`${pair} is not allowed, ${says.length} times (allowed ${left[pair] ?? 0}): ${says.join(", ")}`),
    ),
  ...Object.entries(left)
    .filter(([pair, allowed]) => (found[pair]?.length ?? 0) < allowed)
    .map(([pair, allowed]) =>
      tells(`${pair} happens ${found[pair]?.length ?? 0} times now: lower its count from ${allowed}`),
    ),
];

export const tell = (amiss, right) => {
  for (const one of amiss) (one.fails ? console.error : console.log)(`${one.fails ? "x" : "i"}  ${one.says}`);
  if (amiss.some((one) => one.fails)) process.exitCode = 1;
  else console.log(`ok ${right}`);
};
