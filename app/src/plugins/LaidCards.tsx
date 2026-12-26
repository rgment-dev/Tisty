import type { ReactNode } from "react";

interface Props<C> {
  readonly shown: C | null;
  /** Drawn where they will stand, before their document is shown. */
  readonly unseen: readonly (C | null)[];
  /** The one shown is of a document already left, and stays only until the words of the next are drawn. */
  readonly leaving?: boolean;
  readonly fileOf: (card: C) => string;
  readonly draw: (card: C, unseen: boolean) => ReactNode;
}

// One unseen keeps its place in the page once it is shown: a frame that moves loads its page anew.
// Until then it takes no room and is cut short of the window, so a tall one never brings a scrollbar.
export default function LaidCards<C>({ shown, unseen, leaving = false, fileOf, draw }: Props<C>) {
  // The same page goes on under both cards; one with no card has its page made anew, which needs its room kept.
  const follows = unseen.some(Boolean);
  const laid = new Set<string>();
  return [shown, ...unseen].map((one) => {
    if (!one || laid.has(fileOf(one))) return null;
    laid.add(fileOf(one));
    const waits = one !== shown;
    return (
      <div
        key={fileOf(one)}
        inert={waits || leaving}
        aria-hidden={waits || undefined}
        className={
          waits
            ? "card-ahead pointer-events-none sticky top-0 -order-1 -mb-[80vh] h-[80vh] w-full shrink-0 overflow-clip opacity-0"
            : `w-full${leaving && follows ? " card-leaving" : ""}`
        }
      >
        {draw(one, waits)}
      </div>
    );
  });
}
