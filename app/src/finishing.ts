import { fencesIn, finished } from "tisty-editor/read";
import { finishingAnswered, finishingAsked, type Unfinished } from "./api/app";
import type { OpenPlugin } from "./api/pluginOpened";
import { pluginsInForce } from "./api/plugins";
import { meantDrawn } from "./plugins/calls/blocks/handed";
import { lentAmong } from "./plugins/calls/blocks/lending";
import { type BlockSource, pages as drawersOf, WEB_ACROSS } from "./plugins/kept/picture";
import { blockLooks, type Looks } from "./plugins/running/pictures";

type Fenced = (block: BlockSource) => Looks | undefined;

// This window hosts no plugin, so it asks which are in force rather than which are open.
const inForce = async (): Promise<readonly OpenPlugin[]> =>
  (await pluginsInForce().catch(() => null)) ?? [];

const fencedBy = async (
  asked: readonly Unfinished[],
  plugins: readonly OpenPlugin[],
): Promise<(at: number) => Fenced> => {
  const pages = asked.map(({ html, lent = [] }) => ({
    fences: fencesIn(new DOMParser().parseFromString(html, "text/html")),
    drawers: drawersOf(lentAmong(plugins, lent)),
    lent: lentAmong(plugins, lent),
  }));
  const wanted = pages.flatMap(({ fences, drawers }) =>
    fences.filter(({ language }) => drawers.has(language)),
  );
  const looks = wanted.length
    ? await blockLooks(
        wanted.map(({ language, source }) => ({ language, source })),
        WEB_ACROSS,
        [...new Set(pages.flatMap(({ lent }) => lent))],
      ).catch(() => () => null)
    : () => null;
  return (at) => (block) => {
    const { drawers } = pages[at];
    if (drawers.has(block.language)) return looks(block);
    return block.source.trim() && meantDrawn(block.language, drawers) ? null : undefined;
  };
};

export const finishWhatIsAsked = async (): Promise<void> => {
  try {
    const asked = await finishingAsked();
    const fenced = await fencedBy(asked, await inForce());
    const answers = [];
    for (const [at, { name, html }] of asked.entries())
      answers.push({ name, ...(await finished(html, fenced(at))) });
    await finishingAnswered(answers);
  } catch {
    await finishingAnswered(null);
  }
};
