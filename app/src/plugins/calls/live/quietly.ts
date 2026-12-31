import { type Hall, UNSAID, WATCHED_KINDS, type WatchedKind } from "../../events";
import type { Bridge } from "../../kept/bridge";
import type { Finishes, Methods } from "../../kept/method";
import { WATCH_METHOD, watches } from "../../next/live";

const AGAIN_MS = 5_000;
const MOST_APART_MS = 5 * 60_000;
const PROMPT_MS = 1_000;

interface Kept {
  frames: number;
  readonly stop: () => void;
}

/** Tells the plugin of the kinds nobody writes in the store, by reading for it what it would read: only what it is told can tell it that something moved. */
export function watching(hall: Hall): Hall {
  const all = new Map<string, Kept>();

  const keep = (plugin: string, kind: WatchedKind) => {
    const key = `${plugin}/${kind}`;
    const had = all.get(key);
    if (had) had.frames += 1;
    else all.set(key, { frames: 1, stop: follows(hall, plugin, kind) });
    return () => {
      const one = all.get(key);
      if (!one) return;
      one.frames -= 1;
      if (one.frames > 0) return;
      all.delete(key);
      one.stop();
    };
  };

  return {
    get listening() {
      return hall.listening;
    },
    tell: hall.tell,
    join(id, listener) {
      const leaves = hall.join(id, listener);
      const kinds = Object.keys(WATCHED_KINDS) as WatchedKind[];
      const lets = kinds
        .filter((kind) => listener.hears.has(kind))
        .map((kind) => keep(listener.plugin, kind));
      let left = false;
      return () => {
        leaves();
        if (left) return;
        left = true;
        for (const one of lets) one();
      };
    },
  };
}

// Any other says that the plugin may not read it, and what it hears changes when it may again.
const PASSING: ReadonlySet<unknown> = new Set([
  "busy",
  "timeout",
  "failed",
  "behind",
  "changed",
  "full",
  "stopped",
]);

// Only whether it moved matters here, and nothing in the lists it reads is left for this window to finish.
const asSaid: Finishes = async (_plugin, _name, value) => value;

function follows(hall: Hall, plugin: string, kind: WatchedKind): () => void {
  const method = WATCHED_KINDS[kind];
  const since = performance.now();
  let known: string | undefined;
  let missed = 0;
  let gone = false;
  let late: ReturnType<typeof setTimeout> | undefined;

  const hears = (said: string) => {
    // The page reads it by itself as it opens. Read long after that, it may be another already.
    const stale = known === undefined ? performance.now() - since > PROMPT_MS : said !== known;
    known = said;
    missed = 0;
    if (stale) hall.tell(kind, { [plugin]: UNSAID });
  };
  const again = () => {
    if (gone) return;
    clearTimeout(late);
    late = setTimeout(begin, Math.min(AGAIN_MS * 2 ** missed, MOST_APART_MS));
    missed += 1;
  };
  const page = {
    stopped: false,
    call: async (_: string, said: { kind: string; value: unknown }) => {
      if (said.kind === "over") again();
      else hears(JSON.stringify(said.value));
    },
  } as unknown as Pick<Bridge, "call" | "stopped">;
  const { methods, stop } = watches(
    plugin,
    { methods: { [method]: {} } as unknown as Methods },
    () => page,
    asSaid,
  );
  const begin = () => {
    methods[WATCH_METHOD].run({ method }).catch((error: { code?: string }) => {
      if (PASSING.has(error.code)) again();
    });
  };
  begin();
  return () => {
    gone = true;
    clearTimeout(late);
    stop();
  };
}
