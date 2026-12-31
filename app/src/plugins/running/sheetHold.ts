import type { DocRead, DocWritten, TistyMethods } from "tisty-api";
import type { HandAt } from "../../api/plugins";
import { draftLanded, draftSetAside, draftTyped, letDraftGo, pageWrites } from "../../drafts";
import { asideWords, letAsideGo, setAside } from "../../keptAside";
import { holds, PATIENCE, queued, within } from "../../saving";
import { called } from "../kept/called";
import type { Press } from "../kept/gesture";
import type { Method, Typed } from "../kept/method";
import { BridgeRefusal } from "../kept/refusal";
import { keepsWords, landedIn } from "./writing";

const READ = "docs.get" satisfies keyof TistyMethods;
const WRITE = "docs.update" satisfies keyof TistyMethods;
const TEXT_AT_MOST = 500_000;

type Typing = Pick<Press, "at"> & HandAt;

interface Shown {
  readonly plugin: string;
  readonly doc: string;
  readonly file: string;
  readonly writable: () => boolean;
  // Where the person is typing, when they were at it right now.
  readonly typed: () => Promise<Typing | undefined>;
}

interface Hold {
  readonly say: Method["run"];
  readonly close: (lastWords: Promise<unknown>) => void;
}

const told = (args: unknown): string | null => {
  const text = (args as { text?: unknown } | null)?.text;
  if (Object.keys(args ?? {}).some((one) => one !== "text")) throw new BridgeRefusal("invalid");
  if (text === null) return null;
  if (typeof text !== "string") throw new BridgeRefusal("invalid");
  if (text.length > TEXT_AT_MOST) throw new BridgeRefusal("too-big");
  return text;
};

export function holdOn(shown: Shown, methods: Record<string, Method>): Hold {
  const { plugin, doc, file, writable, typed } = shown;
  let text: string | null = null;
  // Who typed those words, when the person did.
  let hand: Promise<Typing | undefined> | undefined;
  // The last key a write stood for.
  let used = Number.NEGATIVE_INFINITY;
  let print: string | undefined;
  let over: string | undefined;
  let landed: string | undefined;
  // What the document said when the page last read or wrote it, which its next words are typed over.
  let there: string | undefined;
  // What the held words were written over, when the page has read newer ones since and not said its own again.
  let basis: { print: string | undefined } | undefined;
  let writing: Promise<unknown> = Promise.resolve();
  let sent = 0;
  let closed = false;

  const { [READ]: read, [WRITE]: write } = methods;
  methods[READ] = {
    ...read,
    run: async (args, ...rest) => {
      const said = (await read.run(args, ...rest)) as DocRead;
      if (said.id === doc) {
        const now = said.print ?? undefined;
        if (now !== print) {
          landed = undefined;
          if (text !== null) basis ??= { print };
        }
        print = now;
        // A part of a long one has no print, and the page cannot write over it.
        there = now === undefined ? undefined : said.body.text;
      }
      return said;
    },
  };
  // A page writes one at a time, so the words it holds may be written long after their last key.
  const handOf = async (args: unknown): Typed => {
    const asked = args as { id?: unknown; text?: unknown } | null;
    const typing = asked?.id === doc && asked.text === text ? hand : undefined;
    const press = await write.hand?.(args);
    if (press) {
      used = Math.max(used, press.at);
      return press;
    }
    const one = await typing;
    if (!one || one.at <= used) return undefined;
    const before = used;
    used = one.at;
    return {
      ...one,
      back: () => {
        used = before;
      },
    };
  };
  methods[WRITE] = {
    ...write,
    hand: handOf,
    run: (args, ...rest) => {
      const asked = args as { id?: unknown; print?: unknown; text?: unknown } | null;
      if (asked?.id !== doc) return write.run(args, ...rest);
      const behind = over !== undefined && asked.print === over;
      if (behind && asked.text === landed) return Promise.resolve({ id: doc, print });
      sent += 1;
      const made = write.run(behind ? { ...asked, print } : args, ...rest).then((said) => {
        print = (said as DocWritten).print;
        landed = asked.text as string;
        there = landed;
        draftLanded(file, landed);
        if (text === landed) text = null;
        return said;
      });
      const work = made.finally(() => {
        sent -= 1;
      });
      writing = work.catch(() => undefined);
      return work;
    },
  };

  const land = async () => {
    // A page that is gone leaves its words to Tisty alone, so nothing here waits for good.
    await (closed ? within(writing).catch(() => undefined) : writing);
    const typing = await hand;
    const words = text;
    if (words === null) return;
    if (landed !== words) {
      const on = basis ? basis.print : print;
      try {
        const args = { id: doc, print: on, text: words };
        const asked = called(plugin, WRITE, args, undefined, typing && { kind: typing.kind, doc });
        const said = (await within(asked)) as DocWritten;
        over = print;
        print = said.print;
        landed = words;
        there = words;
        draftLanded(file, words);
        landedIn(plugin, doc);
      } catch {
        if (!closed) return;
        setAside(file, words);
        draftSetAside(file, words);
      }
    }
    if (text === words) text = null;
  };
  const flush = () => {
    if (text !== null) void queued(file, land);
  };
  const holding = () => text !== null;
  const forgotten = keepsWords(plugin, doc, holding);
  const letGo = holds(flush, { holding });
  const written = pageWrites(file);
  const gone = () => {
    letGo();
    written();
    forgotten();
  };
  // A write that never ends holds the line for good: the words are kept aside meanwhile, until they land.
  const keptMeanwhile = () => {
    let copy: string | undefined;
    let before: string | undefined;
    const late = setTimeout(() => {
      if (text === null) return;
      before = asideWords(file);
      copy = text;
      setAside(file, copy);
    }, PATIENCE);
    return () => {
      clearTimeout(late);
      if (copy === undefined || landed !== copy || asideWords(file) !== copy) return;
      if (before === undefined) letAsideGo(file);
      else setAside(file, before);
    };
  };

  return {
    say: async (args) => {
      if (!writable()) throw new BridgeRefusal("locked");
      const said = told(args);
      const before = text === null ? undefined : hand;
      hand = said === null ? undefined : typed().then(async (now) => now ?? (await before));
      text = said === landed && sent === 0 ? null : said;
      basis = undefined;
      // On the disk at every key, so a crash before the page writes them loses none.
      if (text === null) letDraftGo(file);
      else if (there !== undefined) draftTyped(file, text, there);
      return null;
    },
    // In line from now, so whoever opens the document next, or closes Tisty, waits for these words too.
    close: (lastWords) => {
      closed = true;
      const ended = keptMeanwhile();
      void queued(file, () => lastWords.then(land)).finally(() => {
        ended();
        gone();
      });
    },
  };
}
