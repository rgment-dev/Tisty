import type { DraftFor, Settled } from "tisty-api";
import { call, Refused } from "./bridge.ts";

export interface Draft {
  /** What was left without saving the last time, to go on with it, or null. Who may not write left nothing. */
  left(): Promise<string | null>;
  /** Gives Tisty all that is written so far. `print` names what was there when the person began, if anything was. */
  hold(text: string, print?: string | null): Promise<void>;
  /** Saves it, with its last words. Null when there was nothing to save. */
  save(): Promise<Settled | null>;
  /** Lets go of it. */
  drop(): Promise<void>;
}

/** What the person writes for one place, which Tisty keeps until it is saved: closing the page loses nothing. */
export function draftFor(to: DraftFor): Draft {
  let name: string | null = null;
  let latest: { readonly text: string; readonly print?: string } | null = null;
  let line: Promise<void> = Promise.resolve();
  let isQueued = false;

  // One call at a time: what is typed while one waits goes in it.
  function send(): Promise<void> {
    if (isQueued) return line;
    isQueued = true;
    line = line
      .catch(() => {})
      .then(async () => {
        isQueued = false;
        if (latest === null) return;
        const known = name === null ? {} : { draft: name };
        name = (await call("drafts.hold", { to, ...latest, ...known })).draft;
      });
    return line;
  }

  function forget() {
    name = null;
    latest = null;
  }

  return {
    async left() {
      try {
        const { items } = await call("drafts.get", to.of === undefined ? {} : { of: to.of });
        const mine = items.findLast((one) => to.kind === undefined || one.to.kind === to.kind);
        if (mine === undefined || latest !== null) return null;
        name = mine.draft;
        return mine.text;
      } catch (error) {
        if (error instanceof Refused && error.why === "denied") return null;
        throw error;
      }
    },
    hold(text, print = null) {
      latest = print === null ? { text } : { text, print };
      return send();
    },
    async save() {
      // What could not be held before is tried once more, so nothing is saved without its last words.
      await line.catch(send);
      if (name === null) return null;
      const settled = await call("drafts.save", { draft: name });
      forget();
      return settled;
    },
    async drop() {
      await line.catch(() => {});
      if (name !== null) await call("drafts.drop", { draft: name });
      forget();
    },
  };
}
