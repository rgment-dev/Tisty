import { doesOf } from "./does.ts";
import { patienceFor } from "./patience.ts";

// Tisty runs four calls of a plugin at once, of all its pages together: two pages reading leave none refused.
const READS_AT_ONCE = 2;
// Tisty sends two of a plugin at once, and refuses the third.
const SENT_AT_ONCE = 2;
// Tisty keeps 32 waiting, and refuses the next one with no place in its line.
const WRITES_AT_ONCE = 16;
const AGAIN_MS = 100;
const LONGEST_REST_MS = 2_000;
const READS_WAIT_MS = 6_000;
// What asks the person counts from their click, which lasts a second.
const ASKS_WAIT_MS = 700;

const READS = /\.(?:list|get|search|check|plan|fetch|draw)/;

// The person may be asked before it goes out, however long they take, so no reading waits behind it.
export const isSent = (method: string): boolean => /^network\.fetch$/.test(method);
// What came after the first version of the API says itself what it does, and no name has to tell it.
export const isRead = (method: string): boolean => {
  const does = doesOf(method);
  return does === null ? READS.test(method) && !isSent(method) : does === "reads";
};
// Taking an entry out asks the person, so it is no write that waits its turn.
export const isWrite = (method: string): boolean => {
  const does = doesOf(method);
  if (does !== null) return does === "writes";
  return (
    /^(?:block|docs|store|tasks)\.(?!deleteEntry$)/.test(method) && patienceFor(method) === null
  );
};

// Each says all there is to say, so a later one takes the place of an earlier one that Tisty was busy for.
export const isReplaced = (method: string): boolean =>
  /^(?:(?:block|sheet)\.hold|(?:block|card|sheet)\.resize|block\.(?:propose|setDrawing|update))$/.test(
    method,
  );
// Two of these may speak of different things, so only one that says the same is left out, and they go in order.
export const isInOrder = (method: string): boolean => /^(?:tree\.show|ui\.setItems)$/.test(method);
// It only draws and asks nobody, so no click runs out while it waits.
const isDrawing = (method: string): boolean =>
  /^(?:tree\.show|ui\.setItems|(?:block|card|sheet)\.resize|block\.setDrawing)$/.test(method);

interface Told {
  readonly tree?: string;
  readonly folder?: string;
  readonly items?: readonly object[];
}

// One telling takes the place of another only when it speaks of the same and says as much of it.
function subject(method: string, { tree, folder, items }: Told): string {
  // What is not well formed still goes to Tisty, which says so.
  const named = (Array.isArray(items) ? items : []).map((item: unknown) => {
    const { kind, id, ...says } = Object(item) as Record<string, unknown>;
    // What is sent as undefined does not arrive, so it says nothing.
    const said = Object.keys(says).filter((key) => says[key] !== undefined);
    return JSON.stringify([kind, id, said.sort()]);
  });
  return JSON.stringify([method, tree, folder, named.sort()]);
}

const rest = (ms: number) => new Promise((done) => setTimeout(done, ms));

async function unlessBusy<T>(
  work: () => Promise<T>,
  isBusy: (why: unknown) => boolean,
  within: number,
  isWanted = () => true,
): Promise<T> {
  const until = Date.now() + within;
  let pause = AGAIN_MS;
  for (;;) {
    try {
      return await work();
    } catch (why) {
      if (!isBusy(why) || !isWanted() || Date.now() + pause > until) throw why;
      await rest(pause);
      if (!isWanted()) throw why;
      if (within === Infinity) pause = Math.min(pause * 2, LONGEST_REST_MS);
    }
  }
}

export type Line = <T>(method: string, work: () => Promise<T>, args?: object) => Promise<T>;

function turns(atOnce: number) {
  const next: (() => void)[] = [];
  let running = 0;
  return async <T>(work: () => Promise<T>): Promise<T> => {
    if (running < atOnce) running += 1;
    else await new Promise<void>((mine) => next.push(mine));
    try {
      return await work();
    } finally {
      const after = next.shift();
      if (after) after();
      else running -= 1;
    }
  };
}

/** Reads and writes take turns, and the rest goes at once: what a page holds may be all that is left of it when it goes. What finds Tisty busy is asked again; what writes, Tisty holds in its line. */
export function openLine(isBusy: (why: unknown) => boolean): Line {
  const reading = turns(READS_AT_ONCE);
  const writing = turns(WRITES_AT_ONCE);
  const latest = new Map<string, symbol>();
  const showing = turns(1);
  const sending = turns(SENT_AT_ONCE);
  return (method, work, args = {}) => {
    // What the plugin keeps is read as its last writes left it, so it waits behind them.
    if (method.startsWith("store.") && isRead(method)) {
      return writing(() => unlessBusy(work, isBusy, READS_WAIT_MS));
    }
    if (isRead(method)) return reading(() => unlessBusy(work, isBusy, READS_WAIT_MS));
    if (isSent(method)) return sending(() => unlessBusy(work, isBusy, READS_WAIT_MS));
    if (isInOrder(method) || isReplaced(method)) {
      const about = subject(method, args);
      const mine = Symbol(method);
      latest.set(about, mine);
      const within = isDrawing(method) ? Infinity : ASKS_WAIT_MS;
      const isLast = () => latest.get(about) === mine;
      const tell = () => unlessBusy(work, isBusy, within, isLast);
      // One replaced before its turn is never sent: the newer one says all it would.
      return isInOrder(method)
        ? showing(() => (isLast() ? tell() : Promise.resolve(null as never)))
        : tell();
    }
    // The page may go right after, and with it what waited here.
    if (/^drafts\.hold$/.test(method)) return work();
    // Asked again from here, it would land over a later one, and be lost with the page.
    return isWrite(method) ? writing(work) : unlessBusy(work, isBusy, ASKS_WAIT_MS);
  };
}

/** Runs one at a time; asked while it runs, however many times, it runs once more at the end. */
export function oneAtATime(run: () => Promise<void>): () => void {
  let running = false;
  let again = false;
  const start = async () => {
    running = true;
    do {
      again = false;
      await run().catch((why) => console.warn("it was not done", why));
    } while (again);
    running = false;
  };
  return () => {
    if (running) again = true;
    else void start();
  };
}
