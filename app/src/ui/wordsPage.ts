import {
  docWrite,
  type TaskDoc,
  type TaskDocMade,
  taskDocMake,
  taskDocMerge,
  taskDocOpen,
} from "../core";
import { stepKey, taskKey } from "../drafts";
import { type SaveTurn, turnHeld } from "../saving";

/** The page a task's words are written on: the task's own, or that of one of its steps. */
export interface WordsPage {
  readonly key: string;
  /** What its sheet goes by while no file holds it. */
  readonly unwritten: string;
  /** Whether what the disk holds now is what this window last read or saved there. */
  knows: (print: string) => boolean;
  open: () => Promise<TaskDoc | null>;
  make: (body: string) => Promise<TaskDocMade>;
  write: (file: string, body: string, since?: string, turn?: SaveTurn) => Promise<string>;
  merge: (
    base: string,
    mine: string,
    turn: SaveTurn,
    unheard: readonly number[],
    prefer?: "mine",
  ) => Promise<boolean>;
}

// A command the window does not know answers with whatever it holds, so only a real document counts.
const real = (said: unknown): TaskDoc | null => {
  const one = said as Partial<TaskDoc> | null;
  return typeof one?.file === "string" && typeof one.body === "string" ? (one as TaskDoc) : null;
};

const NAMED =
  /^(?:---\r?\n[\s\S]*?\r?\n---(?:\r?\n|$))?(?:(?:[ \t]*\r?\n)* {0,3}#[ \t][^\n]*(?:\n(?:[ \t]*\r?\n)*|$))?/;

/** The step already says its name over the page, so its heading is kept out of sight and never lost. */
export const headOf = (body: string): string => NAMED.exec(body)?.[0] ?? "";

export const under = (head: string, words: string): string =>
  head && words && !head.endsWith("\n") ? `${head}\n\n${words}` : head + words;

export const wordsPage = (task: string, step?: string): WordsPage => {
  let head = "";
  let print: string | undefined;
  const whole = (words: string) => under(head, words);
  const told = (now: string) => {
    print = now;
    return now;
  };
  return {
    key: step ? stepKey(task, step) : taskKey(task),
    unwritten: step ? `unwritten:${task}/${step}` : `unwritten:${task}`,
    knows: (now) => now === print,
    open: async () => {
      const found = real(await taskDocOpen(task, turnHeld(), step));
      if (!found) return null;
      print = found.print;
      if (!step) return found;
      head = headOf(found.body);
      return { ...found, body: found.body.slice(head.length) };
    },
    make: async (body) => {
      const made = await taskDocMake(task, whole(body), step);
      told(made.print);
      return made;
    },
    write: async (file, body, since, turn) =>
      told((await docWrite(file, whole(body), undefined, since, turn)).print),
    merge: (base, mine, turn, unheard, prefer) =>
      taskDocMerge(task, whole(base), whole(mine), turn, unheard, prefer, step),
  };
};
