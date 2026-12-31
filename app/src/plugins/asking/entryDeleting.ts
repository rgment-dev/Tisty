import type { EntryDeleted } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import { type HandAt, pluginEntryYes } from "../../api/plugins";
import { called } from "../kept/called";
import { type Hand, handless } from "../kept/gesture";
import type { Methods, Waiting } from "../kept/method";
import { askPerson, oneAtATime, type WriteAsked } from "./asking";

const DELETE_ENTRY = "docs.deleteEntry";

type Shown = Omit<WriteAsked, "kind" | "plugin">;

// No memory of a no: the person pressed for this one, and may have closed the window to look at the entry again.
async function deleted(
  plugin: OpenPlugin,
  at: HandAt,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<EntryDeleted> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  const shown = (await called(plugin.id, DELETE_ENTRY, args, signal, at)) as Shown;
  if (!claim()) throw handless();
  let ended: EntryDeleted = {
    answer: "declined",
    print: (args as { print: string }).print,
  };
  const take = async () => {
    try {
      const { print } = await pluginEntryYes(plugin.id, args, at);
      ended = { answer: "done", print };
    } catch (problem) {
      ended = { ...ended, answer: "failed" };
      throw problem;
    }
  };
  const { does, at: where, title, lines, onlyEndings, endings, cut } = shown;
  await waiting(
    askPerson(
      {
        kind: "write",
        plugin: plugin.name,
        from: plugin,
        ...{ does, at: where, title, lines, onlyEndings, endings, cut },
      },
      take,
      signal,
    ),
  );
  if (ended.answer === "done") hand.agreed();
  else if (!signal?.aborted) hand.refused();
  return ended;
}

/** What a page may take out of a document, once the person read what goes. */
export const deletesEntries = (plugin: OpenPlugin, at: HandAt, hand: Hand): Methods => ({
  [DELETE_ENTRY]: {
    permission: "docs.write",
    patient: true,
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => deleted(plugin, at, hand, args, signal, waiting)),
  },
});
