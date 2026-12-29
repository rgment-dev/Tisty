import { BridgeRefusal } from "./bridge";
import { GESTURE } from "./lacking";

/** Said to a call that needed the person's hand behind it and had none left. */
export const handless = () =>
  new BridgeRefusal("denied", {
    data: { lacks: { by: "person", permission: GESTURE, ask: "now" } },
  });

export const GESTURE_MS = 1_000;
// The gesture and the call it allows come through two ports, and WebKit was seen to hand over the call 15 ms sooner.
export const ON_ITS_WAY_MS = 100;
const MOST_PRESSES = 20;

// A write told to try again is still what the person did, though the second that lasts went by meanwhile.
const TRIED_AGAIN_MS = 10_000;

export type Claim = () => boolean;

/** One thing the person pressed or typed, taken by the write it stands for and given back when that wrote nothing. */
export interface Press {
  readonly at: number;
  back(): void;
}

export interface Hand {
  // Asked for as a call comes in, so what Tisty takes to look before it spends the gesture does not count.
  claim(): Promise<Claim | undefined>;
  // A yes brings one more question, and never a copy or a window: the person agreed to what they read, not to those.
  claimToAsk(): Promise<Claim | undefined>;
  agreed(): void;
  refused(): void;
  /** Apart from what asks or opens: the oldest not yet written with, each for one write. */
  press(): Promise<Press | undefined>;
}

export interface Gesture extends Hand {
  made(): void;
  /** When they last pressed or typed, if it was right now. */
  when(): Promise<number | undefined>;
  recent(): boolean;
}

interface Act {
  readonly at: number;
  spent: boolean;
}

export function oneGesture(lasts = GESTURE_MS): Gesture {
  let last: Act | undefined;
  let yes: Act | undefined;
  let presses: { readonly at: number; readonly until: number }[] = [];
  const waiting = new Set<() => void>();
  const act = (): Act => ({ at: performance.now(), spent: false });
  const fresh = (one?: Act) => one !== undefined && performance.now() - one.at < lasts;
  const held = (...acts: (Act | undefined)[]): Claim | undefined => {
    const one = acts.find((each) => fresh(each) && !each?.spent);
    if (!one) return undefined;
    return () => {
      const good = !one.spent;
      one.spent = true;
      return good;
    };
  };
  const next = () =>
    new Promise<void>((done) => {
      const heard = () => {
        clearTimeout(timer);
        waiting.delete(heard);
        done();
      };
      const timer = setTimeout(heard, ON_ITS_WAY_MS);
      waiting.add(heard);
    });
  return {
    made() {
      last = act();
      presses.push({ at: last.at, until: last.at + lasts });
      presses = presses.slice(-MOST_PRESSES);
      for (const one of waiting) one();
    },
    agreed() {
      yes = act();
    },
    refused() {
      for (const one of [last, yes]) if (one) one.spent = true;
    },
    recent: () => fresh(last) || fresh(yes),
    async press() {
      const taken = () => {
        const now = performance.now();
        presses = presses.filter((one) => one.until > now);
        return presses.shift();
      };
      let one = taken();
      if (!one) {
        await next();
        one = taken();
      }
      if (!one) return undefined;
      const { at } = one;
      return { at, back: () => void presses.unshift({ at, until: at + TRIED_AGAIN_MS }) };
    },
    async when() {
      if (!fresh(last)) await next();
      return fresh(last) ? last?.at : undefined;
    },
    async claim() {
      const now = held(last);
      if (now) return now;
      await next();
      return held(last);
    },
    async claimToAsk() {
      const now = held(yes, last);
      if (now) return now;
      await next();
      return held(yes, last);
    },
  };
}

export function handWhile(here: () => boolean, hand: Hand): Hand {
  const stillHere = async (claim: Hand["claim"]) => {
    const one = here() ? await claim() : undefined;
    return one && (() => here() && one());
  };
  return {
    claim: () => stillHere(hand.claim),
    claimToAsk: () => stillHere(hand.claimToAsk),
    agreed: hand.agreed,
    refused: hand.refused,
    press: async () => (here() ? hand.press() : undefined),
  };
}

/** A command they ran in this window is their hand while it runs, and otherwise what they press in the frame. */
export function commanded(running: () => boolean, hand: Hand): Hand {
  const command = handOf(running);
  return {
    ...hand,
    claim: async () => (await command.claim()) ?? hand.claim(),
    claimToAsk: async () => (await command.claimToAsk()) ?? hand.claimToAsk(),
    press: async () => (await command.press()) ?? hand.press(),
  };
}

// A command the person ran is their hand for as long as it runs, however many things it asks.
export function handOf(running: () => boolean): Hand {
  const claim = async () => (running() ? running : undefined);
  const press = async () =>
    running() ? { at: performance.now(), back: () => undefined } : undefined;
  return { claim, claimToAsk: claim, agreed: () => undefined, refused: () => undefined, press };
}
