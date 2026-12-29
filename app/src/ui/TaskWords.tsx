import {
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Asking } from "tisty-editor/edit";
import {
  addPart,
  docBack,
  type Filed,
  stepDates,
  type Task,
  type TaskDoc,
  type TaskDocMade,
} from "../core";
import { useSigning } from "../crediting";
import { useDeskActsIfAny } from "../desk";
import { WROTE } from "../detailing";
import { type Draft, draftOf, fromDisk, keepDraft, letDraftGo } from "../drafts";
import { stamped } from "../format";
import { setAsideToo } from "../keptAside";
import { fill, t } from "../locales";
import { backoff, beat } from "../pacing";
import {
  answered,
  busy,
  codeOf,
  cut,
  holds,
  kept as keptOnce,
  mayHaveWritten,
  queued,
  refusedForGood,
  settled as saved,
  turned,
  unansweredWords,
  within,
} from "../saving";
import { sure } from "../sure";
import type { StepsSeen } from "./dressing";
import { useKeptHeight } from "./heights";
import KeptAside from "./KeptAside";
import type { CardsShown } from "./liveCards";
import type { Viewing } from "./liveSheet";
import type { Seat } from "./pageWriter";
import Skeleton from "./Skeleton";
import { type LoadedSheet, sheetLoaded } from "./sheetLoaded";
import type { PutsBack } from "./sheetProps";
import { StirredBar } from "./Tidied";
import { laidOver } from "./tableMeanwhile";
import { useTaskAsks } from "./taskAsking";
import {
  lateSaves,
  leftUnheard,
  roundOf,
  savedLate,
  shownAgain,
  takenLate,
  takenUnheard,
  takesLate,
  type Unheard,
} from "./taskLate";
import { useEarlier } from "./useEarlier";
import { AT_MOST, SETTLES } from "./useKeeping";
import { useWholeKeys } from "./wholeKeys";
import { type WordsPage, wordsPage } from "./wordsPage";

const ASIDE_SAID_MS = 8000;
const LANDING_MS = 3000;
const UNSEEN: StepsSeen = { said: {}, steps: [] };

// Refusals that a later try can get past; any other waits for the next words or for leaving the app.
const PASSING = new Set([
  "documentHeldOpen",
  "documentBeingWritten",
  "storeBusy",
  "saveStuck",
  "internal",
]);

type Told = (notice: string) => void;

const useAsideTold = (onError?: (problem: unknown) => void): RefObject<Told> => {
  const desk = useDeskActsIfAny();
  const told = useRef<Told>(() => {});
  told.current = (notice) => (desk ? desk.noted(notice, ASIDE_SAID_MS) : onError?.(notice));
  return told;
};

const keptAside = (key: string, words: string, told: Told) => {
  setAsideToo(key, words);
  told(t("inPlaceAside"));
};

// A save on its way is read once it lands, but one that hangs does not keep the page from opening.
const quieted = async (key: string, until: number) => {
  for (let line = busy(key); line && Date.now() < until; line = busy(key))
    await within(line, until - Date.now()).catch(() => {});
};

interface Props {
  task: Task;
  /** Its details are written instead of the task's own words. */
  step?: string;
  /** What the disk holds of the page, when that is told from outside it. */
  print?: string;
  onSettle?: (
    before: string,
    now: string,
    renamed?: readonly [string, string][],
  ) => Promise<string | null>;
  onError?: (problem: unknown) => void;
  onDoc?: (id: string) => void;
  shaping?: boolean;
  view?: Viewing;
  onHeld?: (held: boolean) => void;
  papers?: readonly Filed[];
  onTask?: (id: string) => void;
  onTaskDone?: (id: string, title: string) => void;
  onTaskStep?: (id: string, step: string, done: boolean) => void;
  /** The words of the page are on the disk. */
  onSaved?: () => void;
  /** The page went back to an earlier version, so the task's steps may have moved with it. */
  onWentBack?: () => void;
}

// The core refuses the rest the same way: a part holds no parts, and a routine holds none.
const holdsParts = (task: Task): boolean =>
  task.status === "open" && !task.hidden && !task.part_of && !task.repeat && !task.after;

const UNREAD = 180;
const STEP_UNREAD = 44;

export default function TaskWords({
  task,
  step,
  print,
  onSettle,
  onSaved,
  onError,
  onDoc,
  shaping,
  view,
  onHeld,
  papers,
  onTask,
  onTaskDone,
  onTaskStep,
  onWentBack,
}: Props) {
  const page = useMemo(() => wordsPage(task.id, step), [task.id, step]);
  const [doc, setDoc] = useState<TaskDoc | null>(null);
  const [Sheet, setSheet] = useState<LoadedSheet | null>(null);
  const [seen, setSeen] = useState(0);
  const [turn, setTurn] = useState(0);
  const seat = useRef<Seat["current"]>(null);
  // Handed the disk's words when they moved outside the page, which takes them in where it stands.
  const arrived = useRef<(found: TaskDoc, said?: unknown) => void>(() => {});
  const failed = useRef(onError);
  failed.current = onError;
  const holding = useRef(onHeld);
  holding.current = onHeld;
  const open = task.status === "open";
  const kept = useKeptHeight<HTMLDivElement>(page.key);
  const { asking, picker } = useTaskAsks(
    open ? papers : undefined,
    onError,
    !step && holdsParts(task) ? task.id : undefined,
  );
  const [dates, setDates] = useState<StepsSeen>(UNSEEN);
  const steps = (task.steps ?? [])
    .map((one) => `${one.text}:${one.done}:${Boolean(one.dropped)}`)
    .join("|");
  useEffect(() => {
    let live = true;
    if (!steps || step) return setDates(UNSEEN);
    stepDates(task.id)
      .then((all) => {
        if (!live) return;
        const said: Record<string, string> = {};
        for (const one of all) {
          const parts = [one.born && fill("stepBorn", stamped(one.born))];
          if (one.done) parts.push(fill("stepTicked", stamped(one.done)));
          if (one.dropped) parts.push(fill("stepDropped", stamped(one.dropped)));
          const line = parts.filter(Boolean).join(" · ");
          if (line) said[one.text] = line;
        }
        const steps = all.map((one) => ({ text: one.text, dropped: Boolean(one.dropped) }));
        setDates({ said, steps });
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [task.id, steps, step]);

  const told = useAsideTold(onError);
  // While the page is read again, the one still shown is about to go with whatever it is given.
  const reading = useRef(true);
  useLayoutEffect(
    () =>
      takesLate(
        page.key,
        ({ words, over }) =>
          !reading.current && (seat.current?.((now) => laidOver(over, words, now)) ?? false),
      ),
    [page],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: each page just read is the one shown from now on.
  useLayoutEffect(() => {
    reading.current = !doc;
  }, [seen]);

  useEffect(() => {
    let live = true;
    const { key } = page;
    const until = Date.now() + LANDING_MS;
    reading.current = true;
    const read = page.open;
    const load = async (): Promise<void> => {
      const before = lateSaves(key);
      const [found, ready] = await Promise.all([
        busy(key) ? quieted(key, until).then(read) : read(),
        sheetLoaded(),
        fromDisk(),
      ]);
      if (!live) return;
      if (before !== lateSaves(key) && Date.now() < until) return load();
      if (found) holding.current?.(found.held);
      // A closed task's page takes no more words, so what a draft left for it says of its own is kept aside.
      const left = open ? undefined : draftOf(key);
      if (left && left.words.trimEnd() !== found?.body.trimEnd())
        keptAside(key, left.words, told.current);
      if (!open) letDraftGo(key);
      shownAgain(key);
      setSheet(() => ready);
      setDoc(found);
      setSeen((one) => one + 1);
    };
    load().catch((e) => {
      if (!live) return;
      reading.current = false;
      failed.current?.(e);
    });
    return () => {
      live = false;
    };
  }, [page, open, turn, told]);

  const [wentBackTo, setWentBackTo] = useState<string | null>(null);
  useEffect(() => setWentBackTo(null), [task.id]);
  const typed = useRef<() => Promise<unknown>>(() => Promise.resolve());
  // Steps ticked or written outside the page, by an agent or by taking its word, reach the task first.
  // Once what was typed is saved, the page is read again and takes in whatever moved on the disk.
  const outside = step
    ? `${task.id}#${print ?? ""}`
    : `${task.id}#${steps}#${task.volume?.steps ?? 0}#${task.volume?.steps_done ?? 0}`;
  const outsideBefore = useRef(outside);
  useEffect(() => {
    const before = outsideBefore.current;
    outsideBefore.current = outside;
    if (outside === before || !before.startsWith(`${task.id}#`)) return;
    if (step && (!print || page.knows(print))) return;
    let live = true;
    typed
      .current()
      .then(async (said) => {
        const found = await page.open();
        if (live && found) arrived.current(found, said);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [outside, task.id, step, print, page]);
  const reread = () => {
    setTurn((one) => one + 1);
    onWentBack?.();
  };
  const cardsShown = useMemo(
    () => ({ tasks: true, here: task.id, whole: task.part_of, heard: task }),
    [task],
  );
  const past = useEarlier({
    file: doc?.file || undefined,
    title: task.title,
    page: true,
    cardsShown,
    writable: open && !doc?.held,
    before: () => typed.current(),
    onWentBack: (_, when) => {
      setWentBackTo(when);
      reread();
    },
    onEmptied: () => setWentBackTo(null),
    onError: (e) => onError?.(e),
  });
  const undo = async () => {
    if (!doc?.file || !(await sure(t("backSure")))) return;
    try {
      await typed.current();
      await docBack(doc.file);
      setWentBackTo(null);
      reread();
    } catch (e) {
      onError?.(e);
    }
  };

  // While the page is read, its room stays as it last was, so what is under it never jumps.
  if (!doc || !Sheet)
    return (
      <div
        ref={kept.ref}
        className="task-words relative"
        style={{ minHeight: kept.height ?? (step ? STEP_UNREAD : UNREAD) }}
      >
        {!step && <Skeleton inset="46px 32px" />}
      </div>
    );
  // A task's document is made by the first words written on it, never by looking at the task.
  const make = doc.file || doc.held ? undefined : page.make;
  // Words a failed save left on this computer come back over the page they were typed on.
  const left = doc.held ? undefined : draftOf(page.key);
  return (
    <div ref={kept.ref} className="task-words">
      <Written
        key={`${doc.file}:${seen}`}
        Sheet={Sheet}
        task={task}
        page={page}
        ofStep={Boolean(step)}
        doc={doc}
        seat={seat}
        make={make}
        left={left}
        label={task.steps?.find((one) => one.id === step)?.text ?? task.title}
        onSettle={doc.held ? undefined : onSettle}
        onSaved={onSaved}
        onError={onError}
        onDoc={onDoc}
        onMoved={() => setTurn((one) => one + 1)}
        typed={typed}
        arrived={arrived}
        cardsShown={cardsShown}
        shaping={shaping}
        view={view}
        asking={doc.held ? undefined : asking}
        dates={dates}
        onTask={onTask}
        onTaskDone={onTaskDone}
        onTaskStep={onTaskStep}
        onPart={
          step || doc.held || !holdsParts(task)
            ? undefined
            : (title) => addPart(task.id, title).then((one) => one.id)
        }
      />
      {wentBackTo && (
        <div className="px-8">
          <StirredBar
            said={fill("earlierWentBack", wentBackTo)}
            onBack={open && !doc.held ? () => void undo() : undefined}
            onGone={() => setWentBackTo(null)}
          />
        </div>
      )}
      {doc.file && (
        <div className="flex justify-end px-8">
          <button
            type="button"
            onClick={past.show}
            className="rounded-md px-2 py-1 text-[11.5px] text-faint hover:bg-hover hover:text-ink"
          >
            {t("earlierOfPage")}
          </button>
        </div>
      )}
      {past.view}
      {picker}
    </div>
  );
}

function Written({
  Sheet,
  task,
  page,
  ofStep,
  doc,
  seat,
  make,
  left,
  label,
  onSettle,
  onSaved,
  onError,
  onDoc,
  onMoved,
  typed: leaving,
  arrived,
  cardsShown,
  shaping,
  view,
  asking,
  dates,
  onTask,
  onTaskDone,
  onTaskStep,
  onPart,
}: {
  Sheet: LoadedSheet;
  task: Task;
  page: WordsPage;
  ofStep: boolean;
  doc: TaskDoc;
  seat: Seat;
  make?: (body: string) => Promise<TaskDocMade>;
  left?: Draft;
  label: string;
  onSettle?: (
    before: string,
    now: string,
    renamed?: readonly [string, string][],
  ) => Promise<string | null>;
  onError?: (problem: unknown) => void;
  onDoc?: (id: string) => void;
  onSaved?: () => void;
  onMoved: () => void;
  typed: RefObject<() => Promise<unknown>>;
  arrived: RefObject<(found: TaskDoc, said?: unknown) => void>;
  cardsShown: CardsShown;
  shaping?: boolean;
  view?: Viewing;
  asking?: Asking;
  dates?: StepsSeen;
  onTask?: (id: string) => void;
  onTaskDone?: (id: string, title: string) => void;
  onTaskStep?: (id: string, step: string, done: boolean) => void;
  onPart?: (title: string) => Promise<string | null>;
}) {
  // A task's page keeps its template's sections, so it is written by block alone.
  const { allAsked } = useWholeKeys(true, false);
  const signing = useSigning("inside");
  const { key } = page;
  const [text, setText] = useState(left?.words ?? doc.body);
  const desk = useDeskActsIfAny();
  const landed = useCallback(() => {
    desk?.carries.current?.changed();
    onSaved?.();
  }, [desk, onSaved]);
  const waiting = useRef<string | null>(null);
  const round = useRef(roundOf(key));
  const told = useAsideTold(onError);
  // What this page sent and was not answered, by turn: one that landed all the same is what the next words were typed over.
  const sent = useRef<Unheard>(new Map());
  const drafted = useCallback(
    (words: string, base: string) => {
      leftUnheard(key, sent.current);
      keepDraft(key, { words, base, sent: [...sent.current.values()] });
    },
    [key],
  );
  // A draft left by an earlier try says no less than what is sent after it, or the page opened next would go back to it.
  const caughtUp = useCallback(
    (words: string, base: string) => {
      if (round.current === roundOf(key) && draftOf(key)) drafted(words, base);
    },
    [key, drafted],
  );
  // The page shown since took the draft there was as it opened, and lets go of any left later once it saves.
  const owed = useCallback(
    (words: string, base: string) =>
      round.current === roundOf(key) ? drafted(words, base) : keptAside(key, words, told.current),
    [key, told, drafted],
  );
  const failed = useRef(onError);
  failed.current = onError;
  const moved = useRef(onMoved);
  moved.current = onMoved;
  const making = useRef(make);
  making.current = make;
  const unsettled = useRef<string | null>(null);
  const line = useRef<Promise<void>>(Promise.resolve());
  const file = useRef(doc.file);
  const [lentFile, setLentFile] = useState(doc.file);
  const called = useCallback((name: string) => {
    file.current = name;
    setLentFile(name);
  }, []);
  const made = useRef<Promise<string> | null>(null);
  // Once the disk has moved on, what was typed over the old words is not written over the new.
  const stale = useRef(false);
  // A draft is woven over the body it was typed on, which is what the disk held then.
  // One sent before Tisty was closed that the disk holds as it went is what the draft was typed over since.
  const landedAs = left?.sent?.some((one) => one.trimEnd() === doc.body.trimEnd());
  const known = useRef(landedAs ? doc.body : (left?.base ?? doc.body));
  // Of the body last read or saved here: a save goes over that one alone, and is refused when the disk holds another.
  const print = useRef(doc.print);
  const learnt = useRef(doc.body);
  const typed = useRef(left?.words ?? doc.body);
  // A settle this page made on its own leaves the sheet's «before» behind, so the next one starts from what was learnt.
  const ahead = useRef(false);
  const [clash, setClash] = useState(false);
  const weaving = useRef<Promise<boolean>>(Promise.resolve(true));
  // Words from the disk handed to the sheet and not drawn yet: a key typed meanwhile was typed over `from`, not over them.
  const taking = useRef<{ from: string; to: string } | null>(null);
  useEffect(() => {
    if (taking.current?.to === text) taking.current = null;
  }, [text]);
  // Read again from the disk: nothing typed here is left to save, or the page going would keep it as a draft.
  const readAgain = useCallback(() => {
    waiting.current = null;
    sent.current.clear();
    cut(key);
    moved.current();
  }, [key]);

  // One given up on may have landed all the same: the core says which, and these words go over it instead.
  const merged = useCallback(
    async (mine: string, prefer?: "mine"): Promise<boolean> => {
      for (;;) {
        const turn = turned();
        const unheard = [...sent.current.keys()];
        sent.current.set(turn.n, mine);
        caughtUp(typed.current, known.current);
        const told = () => {
          sent.current.clear();
          known.current = mine;
          landed();
          return true;
        };
        try {
          const done = await within(page.merge(known.current, mine, turn, unheard, prefer));
          if (!done) {
            sent.current.delete(turn.n);
            return false;
          }
          return told();
        } catch (e) {
          const last = (e as { landed?: number } | null)?.landed ?? 0;
          // The page took these words and only its steps were refused: they are settled from what was learnt before.
          if (last === turn.n) {
            unsettled.current ??= learnt.current;
            return told();
          }
          if (!mayHaveWritten(e)) sent.current.delete(turn.n);
          const words = sent.current.get(last);
          if (codeOf(e) !== "documentMoved" || words === undefined) throw e;
          sent.current.clear();
          known.current = words;
        }
      }
    },
    [page, landed, caughtUp],
  );

  // Typing that came while one weave was out is woven again over it, so none of it is dropped.
  // The page woven comes back to be taken in place; `true` alone when it could not be read again.
  const weave = useCallback(async (): Promise<TaskDoc | boolean> => {
    let mine = typed.current;
    const wove = () =>
      merged(mine).catch((e) => {
        if (PASSING.has(codeOf(e) ?? "") || codeOf(e) === "saveLate") throw e;
        return false;
      });
    while (await wove()) {
      if (typed.current === mine) {
        const found = await within(page.open()).catch(() => null);
        if (typed.current === mine) return found ?? true;
      }
      mine = typed.current;
    }
    return false;
  }, [page, merged]);

  // A page another program holds open is tried again on its own, and said once, not at every try.
  const flushing = useRef<() => void>(() => {});
  const retry = useMemo(() => backoff(() => flushing.current()), []);
  const heldSaid = useRef(false);
  // A page that is gone sends nothing more: its words wait in the draft, and a late retry would write them over newer ones.
  const live = useRef(true);
  useEffect(() => () => retry.reset(), [retry]);

  // The woven page replaces the words where they changed: the sheet stays, and so do its caret and focus.
  const tookIn = useCallback(
    ({ body, print: seen }: TaskDoc) => {
      waiting.current = null;
      stale.current = false;
      print.current = seen;
      sent.current.clear();
      retry.reset();
      heldSaid.current = false;
      // What the agent wrote is the task's already: only what is typed after it is still to settle.
      if (unsettled.current === null) learnt.current = body;
      answered(key);
      letDraftGo(key);
      taking.current = body === typed.current ? null : { from: typed.current, to: body };
      known.current = body;
      typed.current = body;
      setText(body);
    },
    [key, retry],
  );

  // The page could not be reached, which is no clash: it is tried again as any save is.
  const triedLater = useCallback(
    (problem: unknown) => {
      stale.current = false;
      print.current = "";
      owed(typed.current, known.current);
      waiting.current = typed.current;
      if (live.current) retry.later();
      if (!heldSaid.current) failed.current?.(problem);
      heldSaid.current = true;
    },
    [owed, retry],
  );

  // What was typed is woven into what moved on beneath it, or kept until the person chooses.
  // The weave waits in the save's line, so leaving the app waits for it before asking.
  const clashed = useCallback(
    (e: unknown) => {
      const named = (e as { name?: string } | null)?.name;
      if (!file.current && named) called(named);
      if (stale.current) return;
      stale.current = true;
      // Taken in inside the line, so whoever waits on the saves finds the page already settled.
      weaving.current = queued(key, async () => {
        const woven = await weave();
        if (typeof woven === "object") {
          tookIn(woven);
          return true;
        }
        if (woven) {
          readAgain();
          return true;
        }
        owed(typed.current, known.current);
        setClash(true);
        return false;
      }).catch((problem: unknown) => {
        triedLater(problem);
        return false;
      });
    },
    [key, weave, tookIn, readAgain, called, owed, triedLater],
  );

  // The first words written make the file; whatever comes after waits for it to be there.
  const ensure = useCallback(
    (body: string): Promise<string> => {
      if (file.current) return Promise.resolve(file.current);
      const asked = making.current;
      if (!asked) return Promise.reject(new Error("unwritable"));
      made.current ??= asked(body).then(
        (one) => {
          called(one.file);
          print.current = one.print;
          return one.file;
        },
        (e: unknown) => {
          made.current = null;
          throw e;
        },
      );
      return made.current;
    },
    [called],
  );

  // Settles wait their turn, so two of them never weigh the same old text and add a step twice.
  const settled = (
    before: string,
    now: string,
    renamed?: readonly [string, string][],
    own = false,
  ) => {
    if (!onSettle) return;
    line.current = line.current.then(async () => {
      const from = unsettled.current ?? (own || ahead.current ? learnt.current : before);
      ahead.current = own;
      let refused: unknown = null;
      const problem = await ensure(now)
        .then(() => onSettle(from, now, renamed))
        .catch((e: unknown) => {
          refused = e;
          if ((e as { code?: string } | null)?.code === "documentMoved") return "documentMoved";
          failed.current?.(e);
          return "failed";
        });
      if (problem === null || problem === WROTE) {
        if (unsettled.current === from) unsettled.current = null;
        learnt.current = now;
        return;
      }
      // A settle that failed left its lines unlearnt, so the next one still starts from its text.
      unsettled.current ??= from;
      if (problem === "documentMoved") clashed(refused);
    });
  };

  const pace = useMemo(() => beat(() => flushing.current(), SETTLES, AT_MOST), []);
  const flush = useCallback(() => {
    pace.stop();
    const next = waiting.current;
    waiting.current = null;
    if (next === null) return;
    if (!live.current) return owed(next, known.current);
    // While a clash waits on the person, what is typed over it stays on this computer, kept up to date.
    if (stale.current) return drafted(next, known.current);
    const base = known.current;
    caughtUp(next, base);
    // Kept, so a save that failed is still owed when the app is left, and a draft holds the words.
    let nth = 0;
    const saving = keptOnce(key, next, async (turn) => {
      nth = turn.n;
      sent.current.set(turn.n, next);
      const first = !file.current && !made.current;
      const into = await ensure(next);
      if (first) return print.current;
      const fresh = await page.write(into, next, print.current, turn);
      // Its words are on the disk, however late it is answered.
      if (draftOf(key)?.words === next) letDraftGo(key);
      return fresh;
    });
    // One given up on that lands later tells nothing here: what is known by then may be newer.
    const answers = (fresh: string | undefined) => {
      print.current = fresh;
      sent.current.clear();
      landed();
      known.current = next;
      letDraftGo(key);
      retry.reset();
      heldSaid.current = false;
    };
    const refused = (e: unknown) => {
      const code = codeOf(e);
      const { name, landed: last } = (e ?? {}) as { name?: string; landed?: number };
      // Refused outright it is not on the disk, so a page held for long keeps none of what it tried.
      if (!mayHaveWritten(e)) sent.current.delete(nth);
      // Refused by the core and not called off here: the page was taken by another window, or by this one before it was loaded again.
      const taken = code === "saveLate" && Boolean(name);
      if (code === "saveLate" && !taken) return;
      // Words typed since this save went out are newer than what it carried: the draft and the next try hold them.
      const newest = typed.current;
      if (round.current !== roundOf(key) && !refusedForGood(e)) {
        if (unansweredWords(key) === next) answered(key);
        return owed(newest, base);
      }
      if (!refusedForGood(e)) drafted(newest, base);
      if (code === "documentMoved" || taken) {
        // One given up on that landed after all: this page's words were typed over those, not over what was known before.
        known.current = sent.current.get(last ?? 0) ?? known.current;
        clashed(e);
      } else if (refusedForGood(e)) failed.current?.(e);
      else {
        // A refusal that may pass is tried again on its own, and leaving the app sends the words once more.
        waiting.current ??= newest;
        if (live.current && PASSING.has(code ?? "")) retry.later();
        if (!heldSaid.current) failed.current?.(e);
        heldSaid.current = true;
      }
    };
    void saving.then(answers, refused);
  }, [key, page, ensure, clashed, retry, pace, landed, owed, drafted, caughtUp]);
  flushing.current = flush;

  // Leaving the app, or the page, settles what the view still held: the Markdown view tells its boxes only when it closes.
  const settleLeft = () => {
    if (!onSettle || stale.current) return;
    if (typed.current === learnt.current) return;
    void queued(key, () => {
      if (!stale.current && typed.current !== learnt.current)
        settled(learnt.current, typed.current, undefined, true);
      return line.current;
    });
  };
  const parting = useRef(() => {});
  parting.current = () => {
    flush();
    settleLeft();
  };

  // Only leaving settles: a flush asked mid-typing would make a step of a line still being written.
  useEffect(
    () =>
      holds(() => flushing.current(), {
        task: task.id,
        resend: () => parting.current(),
        // Words on the screen the disk does not hold yet: leaving the app asks first.
        holding: () => typed.current !== known.current,
      }),
    [task.id],
  );
  // Words that moved on the disk reach the page only when nothing typed is waiting; otherwise they are woven.
  // The sheet takes them where they changed, so the caret and the block being written stay put.
  useEffect(() => {
    arrived.current = (found, said) => {
      const { file: named, body } = found;
      // An agent's tick can make the page the template stood for, so the first words typed go into it.
      if (!file.current && named) called(named);
      if (stale.current) return;
      // Read before a save that has landed since, or with one on its way: what it says is woven, never taken as it is.
      const older = (typeof said === "string" && said !== known.current) || Boolean(busy(key));
      if (body === known.current) {
        if (!older) print.current = found.print;
        return;
      }
      if (older || waiting.current !== null || typed.current !== known.current)
        return clashed(null);
      taking.current = body === typed.current ? null : { from: typed.current, to: body };
      known.current = body;
      print.current = found.print;
      sent.current.clear();
      typed.current = body;
      if (unsettled.current === null) learnt.current = body;
      setText(body);
    };
  }, [arrived, clashed, called, key]);
  useEffect(() => {
    // Words a save or a weave could not place are only on the screen, so whoever would write over the page is refused.
    leaving.current = async () => {
      flush();
      await saved();
      const placed = stale.current ? await weaving.current : typed.current === known.current;
      if (!placed) return Promise.reject({ code: "unsavedStays" });
      return known.current;
    };
  }, [leaving, flush]);
  useEffect(() => {
    window.addEventListener("blur", flush);
    return () => {
      window.removeEventListener("blur", flush);
    };
  }, [flush]);
  // The last words go as the page does; whatever answers after finds it gone and arms no retry.
  useEffect(
    () => () => {
      parting.current();
      live.current = false;
    },
    [],
  );

  // A draft left by a failed save is woven over the page it was typed on, or made into it when there is none yet.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only once, as the page opens.
  useEffect(() => {
    const unheard = takenUnheard(key);
    if (!left) return;
    for (const [n, words] of unheard) sent.current.set(n, words);
    if (file.current) return clashed(null);
    waiting.current = left.words;
    flush();
  }, []);

  const inPage = useRef<PutsBack>(null);
  const wrote = (next: string) => {
    setText(next);
    typed.current = next;
    // The sheet wrote over the words it held before the disk's reached it: those keys are woven over the disk's.
    const took = taking.current;
    if (took && !stale.current) {
      taking.current = null;
      known.current = took.from;
      waiting.current = null;
      return clashed(null);
    }
    waiting.current = next;
    pace.soon();
  };

  // Words of a field left open answer once the page is gone, and are saved there and then, with no retry.
  const keptLate = (words: string, over = typed.current) => {
    // Opened again since, the page may say more than this one knows: these words go over that, never in its place.
    if (round.current !== roundOf(key)) {
      if (!takenLate(key, { words, over })) keptAside(key, words, told.current);
      return;
    }
    const next = laidOver(over, words, typed.current);
    if (next === null) return keptAside(key, words, told.current);
    savedLate(key);
    typed.current = next;
    waiting.current = next;
    const stays = live.current;
    live.current = true;
    parting.current();
    live.current = stays;
  };

  const mineStands = () => {
    const mine = typed.current;
    // What was typed while these words were on their way goes after them, and the page is woven with it.
    const goesOn = () => {
      if (typed.current === mine) return readAgain();
      waiting.current = typed.current;
      flushing.current();
    };
    setClash(false);
    // What the page moved on with stays wherever it does not clash with these words.
    ensure(mine)
      .then(() => merged(mine, "mine"))
      .then(() => {
        // Should the page not be read again, what is typed on it from here is woven like any other.
        stale.current = false;
        print.current = "";
        settled(learnt.current, mine);
        return line.current;
      })
      .then(goesOn, (e: unknown) => {
        // With no answer they may be there already: they are tried again, and asked about only if they still clash.
        if (mayHaveWritten(e)) return triedLater(e);
        failed.current?.(e);
        setClash(true);
      });
  };

  return (
    <>
      {clash && (
        <div className="mb-2 flex flex-wrap items-center gap-x-3 gap-y-1 px-8 text-[11.5px]">
          <span className="text-soft">{t("documentMoved")}</span>
          <button
            type="button"
            onClick={mineStands}
            className="rounded-[10px] border border-line px-2 py-0.5 text-[11.5px] hover:bg-hover"
          >
            {t("clashSave")}
          </button>
          <button
            type="button"
            onClick={readAgain}
            className="rounded-[10px] border border-line px-2 py-0.5 text-[11.5px] hover:bg-hover"
          >
            {t("clashLook")}
          </button>
        </div>
      )}
      {!clash && (
        <KeptAside
          key={key}
          file={key}
          style={{ paddingInline: 32 }}
          writable={!doc.held}
          onPutBack={(words) => inPage.current?.(words) || wrote(words)}
          onError={(problem) => onError?.(problem)}
        />
      )}
      <Sheet
        file={doc.file || page.unwritten}
        fileNow={() => file.current}
        lentFile={lentFile}
        seat={seat}
        putsBack={inPage}
        value={text}
        label={label}
        reading={doc.held}
        allAsked={allAsked}
        inline
        stepless={ofStep}
        shaping={shaping}
        view={view}
        onWrite={wrote}
        onKeep={keptLate}
        onAside={(words) => setAsideToo(key, words)}
        onSettle={onSettle ? settled : undefined}
        onFail={onError}
        onDoc={onDoc}
        asking={asking}
        stepDates={dates}
        signing={signing}
        cardsShown={cardsShown}
        again={onPart ? "parts" : ""}
        onTask={onTask}
        onTaskDone={onTaskDone}
        onTaskStep={onTaskStep}
        onPart={onPart}
      />
    </>
  );
}
