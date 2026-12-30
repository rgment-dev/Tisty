import type { Bridge, Methods } from "./bridge";
import { type Hall, UNSAID, WATCHED_KINDS, type WatchedKind } from "./events";
import { WATCH_METHOD, watches } from "./next/live";

const AGAIN_MS = 5_000;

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

function follows(hall: Hall, plugin: string, kind: WatchedKind): () => void {
  const method = WATCHED_KINDS[kind];
  let read = false;
  let late: ReturnType<typeof setTimeout> | undefined;
  // The first answer is what the page reads by itself as it opens, and one that is over has nothing more to say.
  const page = {
    stopped: false,
    call: async (_: string, said: unknown) => {
      if ((said as { kind?: string }).kind === "over") return;
      if (read) hall.tell(kind, { [plugin]: UNSAID });
      read = true;
    },
  } as unknown as Pick<Bridge, "call" | "stopped">;
  const { methods, stop } = watches(
    plugin,
    { methods: { [method]: {} } as unknown as Methods },
    () => page,
  );
  const begin = () => {
    methods[WATCH_METHOD].run({ method }).catch((error: { code?: string }) => {
      if (error.code === "busy" || error.code === "timeout") late = setTimeout(begin, AGAIN_MS);
    });
  };
  begin();
  return () => {
    clearTimeout(late);
    stop();
  };
}
