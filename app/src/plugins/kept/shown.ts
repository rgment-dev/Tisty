import { pluginSend } from "../../api/plugins";
import type { Waiting } from "./method";

// Rust gives a request less than this once it goes, so one that takes longer is on screen, waiting for the person.
export const SENT_WITHIN_MS = 9_000;

const LOOKS_AGAIN_MS = 1_000;

export const shown = <T>(asked: Promise<T>, waiting: Waiting): Promise<T> => {
  const late = setTimeout(() => void waiting(asked).catch(() => undefined), SENT_WITHIN_MS);
  return asked.finally(() => clearTimeout(late));
};

const rest = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

const isAskedOf = (plugin: string) =>
  pluginSend().then(
    (now) => now?.plugin.id === plugin,
    () => false,
  );

// One that said it waits long may be only waiting, and then the page is as answerable as ever: Rust is asked which it is.
export const shownMeanwhile = <T>(
  plugin: string,
  asked: Promise<T>,
  waiting: Waiting,
): Promise<T> => {
  let over = false;
  const ends = () => {
    over = true;
  };
  const read = async () => {
    while (!over && (await isAskedOf(plugin))) await rest(LOOKS_AGAIN_MS);
  };
  const looks = async () => {
    while (!over) {
      await rest(LOOKS_AGAIN_MS);
      if (!over && (await isAskedOf(plugin))) await waiting(read());
    }
  };
  void looks();
  return asked.finally(ends);
};

export const waitsLong = (args: unknown): boolean =>
  typeof (args as { waitSeconds?: unknown } | null)?.waitSeconds === "number";
