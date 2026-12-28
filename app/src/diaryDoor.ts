import { useSyncExternalStore } from "react";
import {
  type AskAnswer,
  type DiaryPolicy,
  type DiaryReach,
  diaryPolicy,
  diaryPolicySet,
  docAskAnswer,
} from "./api/documents";
import { onTold } from "./api/events";
import { fixedDay } from "./format";
import { fill, type Word } from "./locales";

export const REACHES: readonly (readonly [DiaryReach, Word])[] = [
  ["closed", "diaryReachClosed"],
  ["ask", "diaryReachAsk"],
  ["open", "diaryReachOpen"],
];

// What moves the history, from here, from an agent or from another computer.
const MOVES = ["diaryDoor", "stirred", "carried", "brought"] as const;

let kept: DiaryPolicy | null = null;
let line: Promise<unknown> = Promise.resolve();
let coming: Promise<DiaryPolicy> | null = null;
let hush: (() => void) | null = null;
const watching = new Set<() => void>();

const shown = (policy: DiaryPolicy | null) => {
  kept = policy;
  for (const one of watching) one();
};

// One at a time: an answer read before a choice never lands over it.
const inLine = (ask: () => Promise<DiaryPolicy>): Promise<DiaryPolicy> => {
  const mine = line.then(ask).then((policy) => {
    if (watching.size > 0) shown(policy);
    return policy;
  });
  line = mine.catch(() => undefined);
  return mine;
};

export const lookAtDoor = (): Promise<DiaryPolicy> => {
  coming ??= inLine(() => {
    coming = null;
    return diaryPolicy();
  });
  return coming;
};

export const turnDoor = (agents: DiaryReach): Promise<DiaryPolicy> =>
  inLine(() => diaryPolicySet(agents));

export const answerAsk = (id: string, answer: AskAnswer): Promise<DiaryPolicy> =>
  inLine(() => docAskAnswer(id, answer));

const hear = () => {
  const offs = MOVES.map((word) => onTold(word, () => void lookAtDoor().catch(() => undefined)));
  return () => {
    for (const off of offs) off.then((stop) => stop()).catch(() => undefined);
  };
};

const subscribe = (change: () => void) => {
  watching.add(change);
  hush ??= hear();
  return () => {
    watching.delete(change);
    if (watching.size > 0) return;
    hush?.();
    hush = null;
    kept = null;
  };
};

/** Who may read the diary, as the history says it now; null until it is read. */
export const useDiaryDoor = (): DiaryPolicy | null => useSyncExternalStore(subscribe, () => kept);

// «Ask me» stays out of reach until the log can keep it: before its date or with a computer behind.
export const askBarred = (policy: DiaryPolicy): string | null => {
  if (policy.asksFrom) return fill("diaryAskFrom", fixedDay(policy.asksFrom));
  if (policy.behind.length > 0)
    return fill("diaryAskBehind", policy.behind.map((one) => `«${one}»`).join(", "));
  return null;
};
