import { type ReactNode, useRef } from "react";

interface Props<C> {
  readonly shown: C | null;
  /** Drawn where they will stand, before their document is shown or after it was left. */
  readonly unseen: readonly (C | null)[];
  /** The one shown is of a document already left, and stays only until the words of the next are drawn. */
  readonly leaving?: boolean;
  /** The one shown takes its room already, out of sight until it is drawn. */
  readonly veiled?: boolean;
  readonly fileOf: (card: C) => string;
  readonly draw: (card: C) => ReactNode;
}

// One unseen keeps its place in the page once it is shown, and the others theirs: a frame that moves loads its page anew.
// Until then it takes no room and is cut short of the window, so a tall one never brings a scrollbar.
export default function LaidCards<C>(props: Props<C>) {
  const { shown, unseen, leaving = false, veiled = false, fileOf, draw } = props;
  const order = useRef<readonly string[]>([]);
  const cards = new Map<string, C>();
  for (const one of [shown, ...unseen])
    if (one && !cards.has(fileOf(one))) cards.set(fileOf(one), one);
  const stay = order.current.filter((file) => cards.has(file));
  order.current = [...stay, ...[...cards.keys()].filter((file) => !stay.includes(file))];
  return order.current.map((file) => {
    const one = cards.get(file) as C;
    const waits = one !== shown;
    return (
      <div
        key={file}
        inert={waits || leaving || veiled}
        aria-hidden={waits || veiled || undefined}
        className={
          waits
            ? "card-ahead pointer-events-none sticky top-0 -order-1 -mb-[80vh] h-[80vh] shrink-0 overflow-clip opacity-0"
            : `lent-above${leaving ? " card-leaving" : ""}`
        }
      >
        {draw(one)}
      </div>
    );
  });
}
