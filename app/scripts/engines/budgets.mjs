import { existsSync, readFileSync } from "node:fs";

export const BASELINE = new URL("./pace-baseline.json", import.meta.url);
const MARGIN = 1.25;
const MEDIAN_FROM = 20;
const P95_FROM = 100;
const BLOCKING = new Set(["Chromium"]);
// A frame p95 moves by whole frames, so one more frame than its base is never a regression on its own.
const FRAME_MS = 1000 / 60;
const FLOORS = { key: 2, frame: FRAME_MS, act: 25, ratio: 0.5 };
// The short page pays for the machine and hardly for the page, and is itself held to its base as it is.
const SHORT = "short ";
const MACHINE = `${SHORT}every key: work`;
// No runner seen goes faster than this: a short page under it got better, and that is no reason to ask more of the others.
const FASTEST = 0.8;

const GOALS = {
  short: { frame: [8, 16], acts: { open: 300, "Ctrl+E in": 300, "Ctrl+E out": 300, "paste 3 KB": 100, "paste 100 KB": 1000 } },
  mid: { frame: [12, 25], acts: {} },
  guide: { frame: [25, 50], work: 10, acts: { open: 1500, "Ctrl+E in": 1500, "Ctrl+E out": 1500 } },
};
const GOAL_RATIO = 3;

const sortedOf = (some, measure) => some.map((one) => one[measure]).sort((a, b) => a - b);
export const median = (some, measure) => {
  const sorted = sortedOf(some, measure);
  return sorted[Math.floor(sorted.length / 2)];
};
export const p95 = (some, measure) => {
  const sorted = sortedOf(some, measure);
  return sorted[Math.max(0, Math.ceil(sorted.length * 0.95) - 1)];
};

const rounded = (value) => Math.round(value * 10) / 10;
export const shown = (value) => (Math.abs(value - Math.round(value)) < 0.05 ? String(Math.round(value)) : value.toFixed(1));

const ratioOf = (keys) => {
  const short = keys.filter((one) => one.doc === "short");
  const guide = keys.filter((one) => one.doc === "guide");
  return short.length && guide.length ? median(guide, "work") / Math.max(median(short, "work"), 1) : null;
};

export const measuredOf = (docs, kinds, keys, acts) => {
  const measured = [];
  for (const doc of docs) {
    for (const kind of [...kinds, "every key"]) {
      const some = keys.filter((one) => one.doc === doc && (kind === "every key" || one.kind === kind));
      if (some.length < MEDIAN_FROM) continue;
      if (some.length >= P95_FROM) measured.push({ name: `${doc} ${kind}: frame p95`, unit: "frame", value: p95(some, "ms") });
      measured.push({ name: `${doc} ${kind}: work`, unit: "key", value: median(some, "work") });
    }
    for (const act of new Set(acts.filter((one) => one.doc === doc).map((one) => one.act))) {
      const some = acts.filter((one) => one.doc === doc && one.act === act);
      measured.push({ name: `${doc} ${act}`, unit: "act", value: median(some, "ms") });
    }
  }
  const ratio = ratioOf(keys);
  if (ratio !== null) measured.push({ name: "guide over short: work", unit: "ratio", value: ratio });
  return measured.map((one) => ({ ...one, value: rounded(one.value) }));
};

export const baseline = () => (existsSync(BASELINE) ? JSON.parse(readFileSync(BASELINE, "utf8")) : null);

export const baseOf = (engines, measuredBy) => ({
  measured: new Date().toISOString().slice(0, 10),
  runner: process.env.ImageOS ?? process.platform,
  ...Object.fromEntries(engines.map((engine) => [engine, Object.fromEntries(measuredBy[engine].map((one) => [one.name, one.value]))])),
});

export const machineOf = (engine, measured, base) => {
  const here = measured.find((one) => one.name === MACHINE)?.value;
  const was = base?.[engine]?.[MACHINE];
  return here && was ? here / was : null;
};

// Past the margin and a floor both, so a few ms of noise on a small number never fails the run.
export const againstBase = (engine, measured, base) => {
  const held = base?.[engine] ?? {};
  const blocking = BLOCKING.has(engine);
  const machine = Math.max(FASTEST, machineOf(engine, measured, base) ?? 1);
  const over = [];
  const lower = [];
  for (const one of measured) {
    const written = held[one.name];
    if (written === undefined) {
      over.push({ blocking, said: `${engine} ${one.name}: ${shown(one.value)} has no base yet` });
      continue;
    }
    const weighed = one.unit === "key" && !one.name.startsWith(SHORT);
    const was = weighed ? written * machine : written;
    const based = weighed && machine !== 1 ? `${shown(written)}, ${shown(was)} on this machine,` : shown(was);
    if (one.value > was * MARGIN && one.value - was > FLOORS[one.unit])
      over.push({ blocking, said: `${engine} ${one.name}: ${shown(one.value)}, over its base ${based} and the ${Math.round((MARGIN - 1) * 100)} % margin` });
    else if (one.value * MARGIN < Math.min(was, written) && Math.min(was, written) - one.value > FLOORS[one.unit])
      lower.push(`${engine} ${one.name}: ${shown(one.value)}, under its base ${based.replace(/,$/, "")}`);
  }
  const measuredNames = new Set(measured.map((one) => one.name));
  for (const name of Object.keys(held).filter((one) => !measuredNames.has(one)))
    over.push({ blocking, said: `${engine} ${name}: has a base but was not measured this run` });
  return { over, lower };
};

const toGo = (what, value, goal) =>
  `  ${what.padEnd(36)}${shown(value).padStart(8)} / ${shown(goal).padStart(5)}  ${value <= goal ? "met" : `${shown(value - goal)} to go`}`;

export const goalsShown = (engine, keys, acts) => {
  console.log(`${engine}: against «Camino a 10» § 10, a goal and not a gate`);
  for (const [doc, goal] of Object.entries(GOALS)) {
    const mine = keys.filter((one) => one.doc === doc);
    if (mine.length) {
      console.log(toGo(`${doc} key frame median`, median(mine, "ms"), goal.frame[0]));
      console.log(toGo(`${doc} key frame p95`, p95(mine, "ms"), goal.frame[1]));
      if (goal.work) console.log(toGo(`${doc} key work median`, median(mine, "work"), goal.work));
    }
    for (const [act, ms] of Object.entries(goal.acts)) {
      const some = acts.filter((one) => one.doc === doc && one.act === act);
      if (some.length) console.log(toGo(`${doc} ${act}`, median(some, "ms"), ms));
    }
  }
  const ratio = ratioOf(keys);
  if (ratio !== null) console.log(toGo("guide over short, key work", ratio, GOAL_RATIO));
};
