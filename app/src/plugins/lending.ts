import { useEffect, useMemo, useRef, useState } from "react";
import { onTold } from "../api/events";
import type { OpenPlugin } from "../api/pluginOpened";
import { type LentTo, pluginBlocksLent } from "../api/plugins";
import { blocksOf, isMermaid, openPlugins, useHosted } from "./host";

export const LENDING_CHANGED = "tisty:lending-changed";
// A page waits this long for the answer before it is shown; past it, its blocks read as code.
export const ANSWERS_WITHIN_MS = 1_500;

type Lent = Readonly<Record<string, LentTo>>;

const NOBODY: LentTo = { to: [] };

const everywhere = (one: OpenPlugin) => one.lentEverywhere === true;

const others = ({ contributes }: OpenPlugin) =>
  contributes.blocks.some(({ language }) => !isMermaid(language));

// Each plugin is one object for as long as it is open, and so is what is left of it.
const leaving = (stays: (language: string) => boolean) => {
  const left = new WeakMap<OpenPlugin, OpenPlugin>();
  return (one: OpenPlugin): OpenPlugin => {
    const { blocks } = one.contributes;
    if (blocks.every(({ language }) => stays(language))) return one;
    const kept = blocks.filter(({ language }) => stays(language));
    const only = left.get(one) ?? { ...one, contributes: { ...one.contributes, blocks: kept } };
    left.set(one, only);
    return only;
  };
};

const mermaidAlone = leaving(isMermaid);
const withoutMermaid = leaving((language) => !isMermaid(language));

const lentTo = (plugins: readonly OpenPlugin[], { to, keepsDiagrams }: LentTo = NOBODY) =>
  plugins
    .filter((one) => everywhere(one) || to.includes(one.id))
    .map((one) => {
      if (!to.includes(one.id)) return mermaidAlone(one);
      return keepsDiagrams && !everywhere(one) ? withoutMermaid(one) : one;
    });

/** The one that draws the diagrams whatever the page is, with no other block of its own. */
export const lentAnywhere = (plugins = openPlugins()): readonly OpenPlugin[] => lentTo(plugins);

/** The plugins the blocks of each page of a book go to, in the order of its pages. */
export type LentPages = readonly (readonly OpenPlugin[])[];

/** Of `plugins`, those Rust named for one page, and the one of the diagrams. */
export const lentAmong = (plugins: readonly OpenPlugin[], said: LentTo | undefined) =>
  lentTo(plugins, said);

const mustAsk = (plugins: readonly OpenPlugin[]) =>
  blocksOf(plugins.filter((one) => !everywhere(one) || others(one))).length > 0;

const answered = (files: readonly string[]): Promise<Lent> =>
  pluginBlocksLent(files)
    .then((lent) => lent ?? {})
    .catch(() => ({}));

export type LentIn = (file: string | undefined) => readonly OpenPlugin[];

/** Whom the blocks of each document go to, as Rust says now. */
export const lentIn = async (
  files: readonly string[],
  plugins = openPlugins(),
): Promise<LentIn> => {
  const lent = files.length > 0 && mustAsk(plugins) ? await answered(files) : {};
  return (file) => lentTo(plugins, file === undefined ? NOBODY : lent[file]);
};

const within = <T>(asked: Promise<T>, otherwise: T): Promise<T> =>
  Promise.race([
    asked,
    new Promise<T>((done) => setTimeout(() => done(otherwise), ANSWERS_WITHIN_MS)),
  ]);

interface Lending {
  readonly plugins: readonly OpenPlugin[];
  /** Settles once it is known whom the first drawing lends to, or that nobody said it in time. */
  readonly known: () => Promise<unknown>;
}

/** Asked once for each document shown, and again when something of it or of the plugins changes. */
export function useLending(file: string | undefined): Lending {
  const { plugins } = useHosted();
  const asks = file !== undefined && mustAsk(plugins);
  const [said, setSaid] = useState<{ file: string; lent: LentTo } | null>(null);
  const first = useRef<{ of: string; answer: Promise<unknown> } | null>(null);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    if (!asks) return;
    const changed = () => setAgain((times) => times + 1);
    window.addEventListener(LENDING_CHANGED, changed);
    const door = onTold("diaryDoor", changed);
    return () => {
      window.removeEventListener(LENDING_CHANGED, changed);
      void door.then((stop) => stop());
    };
  }, [asks]);

  useEffect(() => {
    if (!asks || file === undefined) {
      first.current = null;
      setSaid(null);
      return;
    }
    let live = true;
    const answer = answered([file]).then((lent) => {
      if (live) setSaid({ file, lent: lent[file] ?? NOBODY });
    });
    if (first.current?.of !== file) first.current = { of: file, answer: within(answer, undefined) };
    return () => {
      live = false;
    };
  }, [file, asks, plugins, again]);

  // The same answer again is the same drawing.
  const now = JSON.stringify(asks && said?.file === file ? said.lent : NOBODY);
  const lent = useMemo(() => lentTo(plugins, JSON.parse(now)), [plugins, now]);
  return { plugins: lent, known: () => first.current?.answer ?? Promise.resolve() };
}
