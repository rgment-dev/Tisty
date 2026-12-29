import type { LiveKind, TalkRead } from "tisty-api";

/** What is known of a conversation once more of it comes: a piece with an id already there takes its place. */
export function joined(before: TalkRead | null, kind: LiveKind, now: TalkRead): TalkRead | null {
  if (kind === "over") return before && { ...before, state: "closed" };
  if (kind !== "more" || before === null) return now;
  const pieces = new Map([...before.items, ...now.items].map((one) => [one.id, one]));
  return { ...now, items: [...pieces.values()] };
}
