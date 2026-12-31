import { useEffect, useRef } from "react";
import type { LeftOff, OpenPlugin } from "../../api/pluginOpened";
import type { Grant } from "../kept/grants";
import { tellsChange } from "../kept/lacking";
import { ownPlace } from "./homes";

const count = (all: readonly string[]) => {
  const times = new Map<string, number>();
  for (const one of all) times.set(one, (times.get(one) ?? 0) + 1);
  return times;
};

/** What there is now that was not there before, and nothing if anything went. */
function added(before: readonly string[], now: readonly string[]): string[] | undefined {
  const was = count(before);
  const come = now.filter((one) => {
    const left = was.get(one) ?? 0;
    if (left > 0) was.set(one, left - 1);
    return left === 0;
  });
  return [...was.values()].some((left) => left > 0) ? undefined : come;
}

const idsOff = ({ off = [] }: Pick<OpenPlugin, "off">) => off.map((one) => one.id);

const restOf = (plugin: OpenPlugin) =>
  JSON.stringify([plugin.id, plugin.print, plugin.hears ?? [], plugin.sleeps ?? false]);

/** What a page may do, kept up to date in the page itself while it goes on. */
export interface PageHeld {
  readonly plugin: OpenPlugin;
  readonly grants: Map<string, Grant>;
  readonly off: LeftOff[];
  /** How many times it was given something as it went on, for whoever has to tell it. */
  readonly given: number;
  /** The person was asked for it from this page and went to give it. */
  onPermission(permission: string): void;
  /** Whether the page goes on with that: the same plugin, that at most was given what this page asked for. */
  takes(next: OpenPlugin): boolean;
}

export function pageHeld(plugin: OpenPlugin): PageHeld {
  let now = plugin;
  let times = 0;
  const asked = new Set<string>();
  const grants = new Map<string, Grant>();
  const off: LeftOff[] = [];
  const holds = (next: OpenPlugin) => {
    now = next;
    grants.clear();
    for (const permission of next.granted) grants.set(permission, { permission });
    off.splice(0, off.length, ...(next.off ?? []));
  };
  holds(plugin);
  const live = Object.defineProperties({ ...plugin } as OpenPlugin, {
    granted: { get: () => now.granted, enumerable: true },
    off: { get: () => now.off, enumerable: true },
  });
  return {
    plugin: live,
    grants,
    off,
    get given() {
      return times;
    },
    onPermission: (permission) => void asked.add(permission),
    takes(next) {
      if (restOf(next) !== restOf(now)) return false;
      const given = added(now.granted, next.granted);
      if (!given?.every((one) => asked.has(one))) return false;
      const back = added(idsOff(next), idsOff(now));
      if (!back || added(given, back)?.length !== 0) return false;
      holds(next);
      if (given.length > 0) times += 1;
      return true;
    },
  };
}

/** `runs` counts the times the page has had to start, and `held` is what the one there now may do. */
export function usePageHeld(owner: OpenPlugin | undefined) {
  const held = useRef<PageHeld | null>(null);
  const runs = useRef(0);
  const place = owner && ownPlace(owner.id);
  const was = useRef(place);
  if (!owner) {
    // The page of one that went is shut then, and not once another takes its place.
    if (held.current) runs.current += 1;
    held.current = null;
  } else if (!held.current?.takes(owner) || was.current !== place) {
    held.current = pageHeld(owner);
    // Counted, never named by what it may do: given and taken away, it may do the same as at first.
    runs.current += 1;
  }
  was.current = place;
  const id = owner?.id;
  const given = held.current?.given ?? 0;
  useEffect(() => {
    if (id && given > 0) tellsChange(id);
  }, [id, given]);
  return { runs: runs.current, held };
}
