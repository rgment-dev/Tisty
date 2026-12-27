import { createContext, type ReactNode, useContext, useEffect } from "react";
import type { Item } from "../attention";
import { fill } from "../locales";
import { type Exit, skip } from "../skipped";
import type { Tab } from "../views";
import { alongPage, Exits, useLeaving } from "./NoticeRows";

interface Heed {
  skipped: Item[];
  onSkip?: (item: Item, how: Exit, from: HTMLElement) => void;
}

const SkipContext = createContext<Heed>({ skipped: [] });

export const useSkipped = (): Item[] => useContext(SkipContext).skipped;

/** Lets the notices of a page be skipped where they show, with the focus and the words of the overview. */
export default function Heeding({
  page,
  skipped,
  children,
}: {
  page: Tab;
  skipped: Item[];
  children: ReactNode;
}) {
  const { top, told, setTold, leave } = useLeaving(alongPage);
  useEffect(() => setTold(""), [page, setTold]);
  const onSkip: Heed["onSkip"] = (item, how, from) =>
    leave(from, fill("skippedSaid", item.said), () => skip(item, how));
  return (
    <SkipContext.Provider value={{ skipped, onSkip }}>
      <div ref={top}>
        <p role="status" aria-live="polite" className="sr-only">
          {told}
        </p>
        {children}
      </div>
    </SkipContext.Provider>
  );
}

export function SkipHere({ item }: { item?: Item }) {
  const { onSkip } = useContext(SkipContext);
  if (!item?.exits || !onSkip) return null;
  return (
    <Exits
      exits={item.exits}
      said={item.said}
      ink="shrink-0 rounded-md text-[11.5px] leading-snug whitespace-nowrap text-soft hover:text-ink"
      onExit={(how, from) => onSkip(item, how, from)}
    />
  );
}
