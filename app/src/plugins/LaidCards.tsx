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
export default function LaidCards<C>({ shown, unseen, leaving = false, fileOf, draw }: Props<C>) {
  return [shown, ...unseen].map((one) => {
    if (!one) return null;
    const waits = one !== shown;
    return (
      <div
        key={fileOf(one)}
        inert={waits || leaving}
        aria-hidden={waits || undefined}
        className={
          waits ? "card-ahead pointer-events-none sticky top-0 h-0 w-full opacity-0" : "w-full"
        }
      >
        {draw(one, waits)}
      </div>
    );
  });
}
