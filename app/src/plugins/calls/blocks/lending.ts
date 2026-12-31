import { useEffect, useMemo, useRef, useState } from "react";
import { onTold } from "../../../api/events";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { pluginBlocksLent } from "../../../api/plugins";
import { PLUGIN_API_NEXT } from "../../../featureFlags";
import { blocksOf, isMermaid } from "../../kept/offered";
import { openPlugins, useHosted } from "../../kept/opened";

export const LENDING_CHANGED = "tisty:lending-changed";
// A page waits this long for the answer before it is shown; past it, its blocks read as code.
export const ANSWERS_WITHIN_MS = 1_500;

type Lent = Readonly<Record<string, readonly string[]>>;

const NOBODY: readonly string[] = [];

const everywhere = (one: OpenPlugin) => one.lentEverywhere === true;

// From 1.1 all it draws goes with its diagrams.
const others = ({ contributes }: OpenPlugin) =>
  !PLUGIN_API_NEXT && contributes.blocks.some(({ language }) => !isMermaid(language));

const alone = new WeakMap<OpenPlugin, OpenPlugin>();

// Each plugin is one object for as long as it is open, and so is what is left of it.
const mermaidAlone = (one: OpenPlugin): OpenPlugin => {
  if (!others(one)) return one;
  const blocks = one.contributes.blocks.filter(({ language }) => isMermaid(language));
  const left = alone.get(one) ?? { ...one, contributes: { ...one.contributes, blocks } };
  alone.set(one, left);
  return left;
};

const lentTo = (plugins: readonly OpenPlugin[], ids: readonly string[] = NOBODY) =>
  plugins
    .filter((one) => everywhere(one) || ids.includes(one.id))
    .map((one) => (ids.includes(one.id) ? one : mermaidAlone(one)));

/** Those that draw whatever the page is, for they cannot let its words out. */
export const lentAnywhere = (plugins = openPlugins()): readonly OpenPlugin[] => lentTo(plugins);

/** The plugins the blocks of each page of a book go to, in the order of its pages. */
export type LentPages = readonly (readonly OpenPlugin[])[];

/** Of `plugins`, those Rust named for one page, and those that draw in any. */
export const lentAmong = (plugins: readonly OpenPlugin[], ids: readonly string[]) =>
  lentTo(plugins, ids);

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

/** Whether one that draws leaves as code what the person closed. */
export const leavesCode = (one: OpenPlugin | undefined): boolean =>
  PLUGIN_API_NEXT && one !== undefined && !everywhere(one);

/** Asked once for each document shown, and again when something of it or of the plugins changes. */
export function useLending(file: string | undefined): Lending {
  const { plugins } = useHosted();
  const asks = file !== undefined && mustAsk(plugins);
  const [said, setSaid] = useState<{ file: string; ids: readonly string[] } | null>(null);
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
      if (live) setSaid({ file, ids: lent[file] ?? NOBODY });
    });
    if (first.current?.of !== file) first.current = { of: file, answer: within(answer, undefined) };
    return () => {
      live = false;
    };
  }, [file, asks, plugins, again]);

  const ids = asks && said?.file === file ? said.ids.join("\n") : "";
  const lent = useMemo(() => lentTo(plugins, ids ? ids.split("\n") : NOBODY), [plugins, ids]);
  return { plugins: lent, known: () => first.current?.answer ?? Promise.resolve() };
}
