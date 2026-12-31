import { pluginsMet } from "../../api/pluginKeeping";

const AGAIN_MS = [500, 2_000, 10_000];

// The welcome presents them, so once it was here they are not presented apart until the next start.
let here = false;

export const metHere = (): boolean => here;

export const welcomedHere = () => {
  here = true;
};

const keep = (tries = 0): Promise<void> =>
  pluginsMet().catch(() => {
    const wait = AGAIN_MS[tries];
    if (wait !== undefined) setTimeout(() => void keep(tries + 1), wait);
  });

export const meetThem = () => {
  here = true;
  void keep();
};

/** As in a window just opened. */
export const unmet = () => {
  here = false;
};
