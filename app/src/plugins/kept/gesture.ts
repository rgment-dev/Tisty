import { GESTURE } from "./lacking";
import { BridgeRefusal } from "./refusal";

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

/** Spends what the person did, and tells whether it was still there to spend. */
export interface Claim {
  (): boolean;
  /** Nothing was asked after all: what this one spent counts again, for what was left of its second. */
  back(): void;
}

const claiming = (spend: () => boolean, back: () => void): Claim =>
  Object.assign(() => spend(), { back });

/** One thing the person pressed or typed, taken by the write it stands for and given back only when the same write is to come again. */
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
  refused: boolean;
}

export function oneGesture(lasts = GESTURE_MS): Gesture {
  let last: Act | undefined;
  let yes: Act | undefined;
  let presses: { readonly at: number; readonly until: number }[] = [];
  const waiting = new Set<() => void>();
  const act = (): Act => ({ at: performance.now(), spent: false, refused: false });
  const fresh = (one?: Act) => one !== undefined && performance.now() - one.at < lasts;
  const held = (...acts: (Act | undefined)[]): Claim | undefined => {
    const one = acts.find((each) => fresh(each) && !each?.spent);
    if (!one) return undefined;
    let mine = false;
    return claiming(
      () => {
        const good = !one.spent;
        one.spent = true;
        mine ||= good;
        return good;
      },
      () => {
        if (mine && !one.refused) one.spent = false;
        mine = false;
      },
    );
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
      for (const one of [last, yes]) {
        if (!one) continue;
        one.spent = true;
        one.refused = true;
      }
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
    if (!one) return undefined;
    return claiming(
      () => here() && one(),
      () => {
        if (here()) one.back();
      },
    );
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
  };
}

// A command the person ran is their hand for as long as it runs, however many things it asks. It is no press of theirs.
export function handOf(running: () => boolean): Hand {
  const claim = async () => (running() ? claiming(running, () => undefined) : undefined);
  return {
    claim,
    claimToAsk: claim,
    agreed: () => undefined,
    refused: () => undefined,
    press: async () => undefined,
  };
}
