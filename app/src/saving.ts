import { draftSetAside, letDraftGo, ofTask, wordsOfTask } from "./drafts";
import { setAside } from "./keptAside";

export const PATIENCE = 30_000;

export type SaveTurn = { hand: string; n: number };

type Sent = { n: number; words: string };

type Left = Sent & { stuck: boolean };

type Holder = {
  flush: () => void;
  resend?: () => void;
  holding?: () => boolean;
  /** The task whose own page it saves. */
  task?: string;
};

type Line = { last: Promise<unknown>; era: number };

const lines = new Map<string, Line>();
const unanswered = new Map<string, Left>();
const mayLand = new Map<string, Sent[]>();
const holders = new Set<Holder>();
let pending = 0;

const hand = Array.from(crypto.getRandomValues(new Uint32Array(2)), (part) =>
  part.toString(36),
).join("");
let turns = 0;

export const turned = (): SaveTurn => {
  turns += 1;
  return { hand, n: turns };
};

/** The turn this window holds already: whoever opens a page with it takes the page and calls off no save on its way. */
export const turnHeld = (): SaveTurn => ({ hand, n: 0 });

const lineOf = (id: string): Line => {
  const line = lines.get(id) ?? { last: Promise.resolve(), era: 0 };
  lines.set(id, line);
  return line;
};

export const queued = <T>(id: string, run: () => Promise<T>): Promise<T> => {
  const line = lineOf(id);
  pending += 1;
  const mine = line.last.then(run).finally(() => {
    pending -= 1;
  });
  const last = mine.catch(() => {});
  line.last = last;
  void last.then(() => {
    if (lines.get(id) === line && line.last === last) lines.delete(id);
  });
  return mine;
};

export const codeOf = (problem: unknown): string | undefined =>
  (problem as { code?: string } | null)?.code;

export const stuck = (problem: unknown): boolean => codeOf(problem) === "saveStuck";

/** Refused so that nobody knows whether the disk took it. */
export const mayHaveWritten = (problem: unknown): boolean =>
  stuck(problem) || codeOf(problem) === "internal";

const SET_ASIDE = new Set(["documentTooLong", "documentLocked", "inTrash"]);

const FOR_GOOD = new Set([...SET_ASIDE, "noSuchDoc"]);

export const refusedForGood = (problem: unknown): boolean => FOR_GOOD.has(codeOf(problem) ?? "");

export const within = <T>(work: Promise<T>, patience = PATIENCE): Promise<T> =>
  new Promise<T>((done, failed) => {
    const late = setTimeout(() => failed({ code: "saveStuck" }), patience);
    work.then(done, failed).finally(() => clearTimeout(late));
  });

const stopped = (id: string, one: Sent) => {
  const first = mayLand.get(id)?.[0];
  mayLand.set(id, first ? [first, one] : [one]);
};

const forget = (id: string) => {
  unanswered.delete(id);
  mayLand.delete(id);
};

export const kept = <T>(
  id: string,
  words: string,
  run: (turn: SaveTurn) => Promise<T>,
): Promise<T> => {
  const line = lineOf(id);
  const era = line.era;
  const uncut = () => line.era === era;
  return queued(id, () => {
    if (!uncut()) return Promise.reject({ code: "saveLate" });
    const turn = turned();
    return within(run(turn)).then(
      (done) => {
        forget(id);
        return done;
      },
      (problem: unknown) => {
        if (!uncut()) throw { code: "saveLate" };
        if (mayHaveWritten(problem)) stopped(id, { n: turn.n, words });
        if (SET_ASIDE.has(codeOf(problem) ?? "")) setAside(id, words);
        if (refusedForGood(problem)) {
          unanswered.delete(id);
          // These words are set aside; words typed since are not, and keep their draft.
          draftSetAside(id, words);
        } else if (codeOf(problem) !== "saveLate")
          unanswered.set(id, { n: turn.n, words, stuck: stuck(problem) });
        throw problem;
      },
    );
  });
};

export const landedWords = (id: string, n?: number): string | undefined =>
  mayLand.get(id)?.find((one) => one.n === n)?.words;

export const readAgain = (id: string): void => {
  mayLand.delete(id);
};

export const lostTrack = (id: string, n?: number): boolean =>
  mayLand.has(id) && landedWords(id, n) === undefined;

export const unansweredWords = (id: string): string | undefined => unanswered.get(id)?.words;

/** Words that reached the disk some other way, by a weave, need no answer any more. */
export const answered = (id: string): void => forget(id);

export const stalledOn = (id: string): boolean => unanswered.get(id)?.stuck ?? false;

// A task's words are sent again by its own page: they are no document a list could write.
export const allUnanswered = (): [string, string][] =>
  [...unanswered].filter(([id]) => !ofTask(id)).map(([id, one]) => [id, one.words]);

export const cut = (id: string): void => {
  const line = lines.get(id);
  if (line) line.era += 1;
  forget(id);
  letDraftGo(id);
};

export const busy = (id: string): Promise<unknown> | undefined => lines.get(id)?.last;

export const holds = (flush: () => void, also: Omit<Holder, "flush"> = {}): (() => void) => {
  const holder = { flush, ...also };
  holders.add(holder);
  return () => {
    holders.delete(holder);
  };
};

type Field = {
  /** What its page goes with: its task and the one that is a part of, or its document. */
  readonly of?: () => readonly (string | undefined)[];
  readonly open: () => boolean;
  readonly handed: () => Promise<boolean>;
};

const fields = new Set<Field>();

export const handsOver = (field: Field): (() => void) => {
  fields.add(field);
  return () => {
    fields.delete(field);
  };
};

/** A field whose page goes before its words are in: whoever waits for the task, or for the app, waits for them too. */
export const partsWith = (of: readonly (string | undefined)[], handed: Promise<unknown>): void => {
  const soon = within(handed.then(() => true));
  const gone = handsOver({ of: () => of, open: () => true, handed: () => soon });
  void soon.catch(() => {}).finally(gone);
};

const handedOver = async (): Promise<boolean> =>
  (await Promise.all([...fields].map((one) => one.handed().catch(() => false)))).every(Boolean);

const holding = () => [...holders].some((one) => one.holding?.() ?? false);

const lasts = () => [...lines.values()].map((one) => one.last);

const landed = async (): Promise<void> => {
  await Promise.allSettled(lasts());
  await Promise.allSettled(lasts());
};

export const settled = async (): Promise<void> => {
  for (const one of holders) one.flush();
  await landed();
};

const HANDED_MS = 3000;

// A field open on a page gives its words before that page closes with a task, but never holds the task for long.
// Answers with the pages asked, which still have those words to save.
export const handedBy = async (...pages: string[]): Promise<string[]> => {
  const until = Date.now() + HANDED_MS;
  const goes = (one: Field) => one.of?.().some((page) => page && pages.includes(page));
  const asked = new Set<Field>();
  const owing: string[] = [];
  // A cell closed by being asked may be on its way only once its page is gone, so whoever is left is looked for again.
  for (;;) {
    const its = [...fields].filter((one) => !asked.has(one) && goes(one) && one.open());
    if (its.length === 0 || Date.now() >= until) return owing;
    for (const one of its) {
      asked.add(one);
      owing.push(...(one.of?.() ?? []).filter((page) => page !== undefined));
    }
    const handed = Promise.allSettled(its.map((one) => one.handed()));
    await within(handed, until - Date.now()).catch(() => {});
  }
};

export const settledFor = async (task: string, flush = true): Promise<void> => {
  const pages = new Set([task]);
  if (flush) {
    for (const page of await handedBy(task)) pages.add(page);
    // Its own page is about to close, so it settles as when it is left; the others only save.
    for (const one of holders) (one.task === task ? (one.resend ?? one.flush) : one.flush)();
  }
  const its = (key: string) =>
    [...pages].some((page) => wordsOfTask(key, page) || key === `settle:${page}`);
  for (let round = 0; round < 2; round += 1)
    await Promise.allSettled([...lines].filter(([key]) => its(key)).map(([, line]) => line.last));
};

export const settledThen = (then: () => Promise<void>) => (): void => {
  void settled().finally(() => void then());
};

const resent = () => {
  for (const one of holders) (one.resend ?? one.flush)();
};

export const resentThen = (then: () => Promise<void>) => (): void => {
  resent();
  const all = fields.size === 0 ? landed() : handedOver().then(resent).then(landed);
  void all.finally(() => void then());
};

export const unsettled = (): boolean =>
  pending > 0 || unanswered.size > 0 || holding() || [...fields].some((one) => one.open());

const left = async (): Promise<boolean> => {
  const whole = fields.size === 0 || (await handedOver());
  resent();
  await landed();
  return !whole || unanswered.size > 0 || holding();
};

export const leftUnsaved = async (patience = PATIENCE): Promise<boolean> => {
  let late: ReturnType<typeof setTimeout> | undefined;
  const gaveUp = new Promise<boolean>((done) => {
    late = setTimeout(() => done(true), patience);
  });
  try {
    return await Promise.race([left(), gaveUp]);
  } finally {
    clearTimeout(late);
  }
};
