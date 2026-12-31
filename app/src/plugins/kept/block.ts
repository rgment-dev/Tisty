import { argued } from "./argued";
import { BridgeRefusal } from "./refusal";

export const SHORTEST = 40;
const TALLEST = 12_000;
const CLIMBS_AT_MOST = 3;
const CLIMBING_MS = 250;
const PREFIX = "language-";

export const languageOf = (code: Element): string | undefined => {
  for (const one of code.classList) if (one.startsWith(PREFIX)) return one.slice(PREFIX.length);
  return undefined;
};

// A frame says how tall it wants to be; one that keeps climbing stops where it got to.
export const sized = (
  framed: () => HTMLIFrameElement,
  heard?: (height: number) => void,
  shortest = SHORTEST,
  tallest = TALLEST,
) => {
  const climbs: number[] = [];
  return async (args: unknown) => {
    const frame = framed();
    const { height } = argued(args, ["height"]);
    if (typeof height !== "number" || !Number.isFinite(height)) throw new BridgeRefusal("invalid");
    const now = Math.min(tallest, Math.max(shortest, Math.ceil(height)));
    const was = Number.parseFloat(frame.style.height) || shortest;
    heard?.(now);
    if (Math.ceil(was) === now) return null;
    if (now > was) {
      const at = Date.now();
      while (climbs.length && at - climbs[0] > CLIMBING_MS) climbs.shift();
      if (climbs.length >= CLIMBS_AT_MOST) return null;
      climbs.push(at);
    }
    frame.style.height = `${now}px`;
    return null;
  };
};
