import { convertFileSrc } from "@tauri-apps/api/core";
import { keptHere } from "../../../api/attachments";
import { serve } from "../../../inUse";

export type Size = readonly [wide: number, tall: number];

const WITHIN_MS = 1_500;
const KEPT_AT_MOST = 500;
const UNKNOWN: Size = [1280, 720];

// A file of the store never changes under its name.
const known = new Map<string, Size>();

const measured = (src: string, gaveUp: AbortSignal): Promise<Size | null> =>
  new Promise((done) => {
    const player = document.createElement("video");
    const ends = (size: Size | null) => {
      player.onloadedmetadata = null;
      player.onerror = null;
      player.removeAttribute("src");
      player.load();
      done(size);
    };
    gaveUp.addEventListener("abort", () => ends(null), { once: true });
    player.onloadedmetadata = () =>
      ends(
        player.videoWidth && player.videoHeight ? [player.videoWidth, player.videoHeight] : UNKNOWN,
      );
    player.onerror = () => ends(null);
    player.preload = "metadata";
    player.muted = true;
    player.src = src;
  });

/**
 * How wide and tall a sound or a film of the store is seen, or null when this window cannot play it or the file is only in
 * the cloud. It is 16:9 for a sound, and for a film the window does not learn soon.
 */
export async function playable(at: string): Promise<Size | null> {
  const had = known.get(at);
  if (had) return had;
  const late = new AbortController();
  const never = new Promise<Size>((done) => {
    late.signal.addEventListener("abort", () => done(UNKNOWN), { once: true });
  });
  const timer = setTimeout(() => late.abort(), WITHIN_MS);
  const learnt = async () => {
    // Asking for the file would bring it down.
    if (!(await keptHere(at)) || late.signal.aborted) return null;
    const real = await serve(at);
    const size = late.signal.aborted ? null : await measured(convertFileSrc(real), late.signal);
    if (!size) return null;
    if (known.size >= KEPT_AT_MOST) known.clear();
    known.set(at, size);
    return size;
  };
  return Promise.race([never, learnt().catch(() => null)]).finally(() => clearTimeout(timer));
}
