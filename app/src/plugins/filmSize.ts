import { convertFileSrc } from "@tauri-apps/api/core";
import { serve } from "../inUse";

export type Size = readonly [wide: number, tall: number];

const WITHIN_MS = 1_500;
const KEPT_AT_MOST = 500;
const UNKNOWN: Size = [1280, 720];
const UNPLAYED = "unplayed";

// A file of the store never changes under its name.
const known = new Map<string, Size>();

const measured = (src: string, gaveUp: AbortSignal): Promise<Size | typeof UNPLAYED | null> =>
  new Promise((done) => {
    const film = document.createElement("video");
    const ends = (size: Size | typeof UNPLAYED | null) => {
      film.onloadedmetadata = null;
      film.onerror = null;
      film.removeAttribute("src");
      film.load();
      done(size);
    };
    gaveUp.addEventListener("abort", () => ends(null), { once: true });
    film.onloadedmetadata = () =>
      ends(film.videoWidth && film.videoHeight ? [film.videoWidth, film.videoHeight] : null);
    film.onerror = () => ends(UNPLAYED);
    film.preload = "metadata";
    film.muted = true;
    film.src = src;
  });

/** How wide and tall a film of the store is, as it is seen: 16:9 when the window does not learn it soon, and null when it cannot play it. */
export async function filmSize(at: string): Promise<Size | null> {
  const had = known.get(at);
  if (had) return had;
  const late = new AbortController();
  const never = new Promise<null>((done) => {
    late.signal.addEventListener("abort", () => done(null), { once: true });
  });
  const timer = setTimeout(() => late.abort(), WITHIN_MS);
  const read = serve(at)
    .then((real) => (late.signal.aborted ? null : measured(convertFileSrc(real), late.signal)))
    .catch(() => null);
  const size = await Promise.race([read, never]).finally(() => clearTimeout(timer));
  if (size === UNPLAYED) return null;
  if (!size) return UNKNOWN;
  if (known.size >= KEPT_AT_MOST) known.clear();
  known.set(at, size);
  return size;
}
