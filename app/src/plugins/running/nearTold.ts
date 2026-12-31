import { useEffect, useRef, useState } from "react";
import type { PluginFrame } from "../kept/frame";
import { type Beside, useBeside } from "./besideOf";

export const VIEW_CHANGED = "view.changed";
const TOLD_TIMEOUT_MS = 2_000;

interface Near extends Beside {
  /** What the page is opened with, and from then on what it was last told. */
  say(): string | undefined;
  /** The page to tell from now on, or none. */
  tells(frame: PluginFrame | null): void;
}

/** What a view that stands beside has next to it, told to its page as the person goes from one thing to another. */
export function useNearTold(
  plugin: string | undefined,
  asked: string | undefined,
  stands: boolean,
): Near {
  const now = useBeside(plugin, asked);
  const { known, near } = now;
  const [met, setMet] = useState(false);
  const latest = useRef<string | undefined>(undefined);
  if (known) latest.current = near;
  const said = useRef<string | undefined>(undefined);
  const page = useRef<PluginFrame | null>(null);

  useEffect(() => {
    if (!stands || !known) return;
    setMet(true);
    const frame = page.current;
    // One still loading is told as it opens.
    if (!frame?.loaded || frame.bridge.stopped || said.current === near) return;
    said.current = near;
    void frame.bridge
      .call(VIEW_CHANGED, near === undefined ? {} : { near }, TOLD_TIMEOUT_MS)
      .catch(() => undefined);
  }, [stands, known, near]);

  const [hands] = useState(() => ({
    say: () => {
      said.current = latest.current;
      return latest.current;
    },
    tells: (frame: PluginFrame | null) => {
      page.current = frame;
    },
  }));
  return { ...now, known: known || (stands && met), ...hands };
}
