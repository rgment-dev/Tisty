import { useEffect, useRef, useState } from "react";
import type { PluginAhead } from "tisty-api";
import { fill, t } from "../../locales";
import { reads } from "../door/methods";
import { leaves } from "../door/opening";
import { pageMethods } from "../door/pageMethods";
import { allAhead, allowedOf } from "../kept/ahead";
import { handWhile, oneGesture } from "../kept/gesture";
import { givesTheKeys } from "../kept/keysKept";
import { viewNames, viewOf } from "../kept/offered";
import { official, useHosted } from "../kept/opened";
import { mountPlugin } from "./frame";
import { escapesIn } from "./keyed";
import { useNearTold } from "./nearTold";
import { usePageHeld } from "./pageHeld";
import { picturesBrought } from "./picturesBrought";
import { settling } from "./settling";
import { tellsShut } from "./shut";
import ViewLoading, { ViewCover } from "./ViewLoading";
import WhoseView from "./WhoseView";

// Past it, a view that never asked for what it said it would is seen as it is, with whatever it says.
export const OPENS_WITHIN_MS = 10_000;

// Focused any sooner, WebView2 leaves the window believing it has no focus, and the frame's shortcuts are dropped.
const focusOnceLoaded = (frame: HTMLIFrameElement) => {
  const page = frame.ownerDocument;
  const from = page.activeElement;
  const loaded = () => {
    const now = page.activeElement;
    if (now === from || now === page.body) givesTheKeys(frame);
  };
  frame.addEventListener("load", loaded, { once: true });
};

const NEAR = "links.getNetwork";

const inAField = (target: EventTarget | null): boolean =>
  target instanceof Element &&
  target.closest("input, textarea, select, [contenteditable]") !== null;

interface Props {
  readonly plugin?: string;
  readonly view?: string;
  readonly near?: string;
  /** It stands beside what the person has open, under a bar that whoever lays it draws. */
  readonly beside?: boolean;
  readonly onGone: () => void;
  readonly onLeave?: () => void;
}

export default function PluginStage({
  plugin,
  view,
  near: asked,
  beside = false,
  onGone,
  onLeave,
}: Props) {
  const into = useRef<HTMLDivElement>(null);
  const [covered, setCovered] = useState(true);
  const [busy, setBusy] = useState(true);
  const [stopped, setStopped] = useState(false);
  const [times, setTimes] = useState(0);
  const answers = useRef(false);
  answers.current = !busy && !covered && !stopped;
  const { plugins, loaded } = useHosted();
  const shown = viewOf(plugins, plugin, view);
  const gone = useRef(onGone);
  gone.current = onGone;
  const leaving = useRef(onLeave);
  leaving.current = onLeave;

  // Also when they come back to it from Settings, which stood in its place while they shut it there.
  useEffect(() => {
    if (!loaded || shown) return;
    if (plugin) void tellsShut(plugin);
    gone.current();
  }, [loaded, shown, plugin]);

  const seen = shown !== undefined;
  useEffect(() => {
    if (!seen || beside) return;
    // Escape leaves it from anywhere in the window, not only from inside its page. Heard after the rest of the window,
    // so a menu or a dialog open over the view shuts first.
    const leave = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || inAField(e.target)) return;
      e.preventDefault();
      const frame = answers.current ? into.current?.querySelector("iframe") : null;
      if (!frame || !escapesIn(frame)) leaving.current?.();
    };
    window.addEventListener("keydown", leave);
    return () => window.removeEventListener("keydown", leave);
  }, [seen, beside]);

  const owner = shown?.plugin;
  const { runs, held } = usePageHeld(owner);
  const { known, near, say, tells } = useNearTold(owner?.id, asked, beside);
  // A page that stands beside stays as the person goes from one thing to another, and is told of each.
  const opensWith = beside ? undefined : near;
  const entry = shown?.item.entry;
  const ownHeader = shown?.item.header === "own";
  const opening = shown?.item.opening ?? "tisty";
  const asks = useRef<readonly PluginAhead[]>([]);
  asks.current = shown?.item.ahead ?? [];
  // biome-ignore lint/correctness/useExhaustiveDependencies: opened again, it is another page
  useEffect(() => {
    const may = held.current;
    if (!may || !entry || !known || !into.current) return;
    const owner = may.plugin;
    setStopped(false);
    // A view the person already left may not move the window when its answer comes late.
    let here = true;
    const gesture = oneGesture();
    const hand = handWhile(() => here, gesture);
    const reading = picturesBrought(reads(owner.id, hand), gesture);
    const grants = may.grants;
    const now = beside ? say() : opensWith;
    const early = allowedOf(asks.current, reading, grants, ({ method, args }) => ({
      ...args,
      ...(method === NEAR && now !== undefined && { near: now }),
    }));
    const covers = opening === "until-asked" && Object.keys(early).length > 0;
    const ahead = allAhead(reading, early, OPENS_WITHIN_MS, () => setCovered(false));
    setCovered(covers);
    setBusy(opening !== "own" && !covers);
    const settled = settling(ahead.methods, () => setBusy(false));
    const late = setTimeout(() => {
      setCovered(false);
      setBusy(false);
    }, OPENS_WITHIN_MS);
    const mounted = mountPlugin(
      into.current,
      {
        id: owner.id,
        page: "view",
        entry,
        hears: owner.hears,
        ...(beside ? { beside: say } : { near: now }),
      },
      {
        methods: {
          ...settled.methods,
          ...pageMethods(owner, () => here, hand),
          ...leaves(
            () => (leaving.current ?? gone.current)(),
            () => here,
          ),
        },
        grants,
        off: may.off,
        onPermission: may.onPermission,
        acting: () => here && gesture.recent(),
        hand,
        onActed: gesture.made,
        onStopped: (fault) => {
          if (!here || !fault) return;
          setCovered(false);
          setBusy(false);
          setStopped(true);
        },
      },
    );
    tells(beside ? mounted : null);
    mounted.frame.className = "h-full w-full border-0";
    mounted.frame.addEventListener("load", settled.loaded, { once: true });
    if (ownHeader && !beside) focusOnceLoaded(mounted.frame);
    return () => {
      here = false;
      clearTimeout(late);
      tells(null);
      settled.stop();
      ahead.stop();
      mounted.stop();
    };
  }, [runs, entry, known, opensWith, beside, say, tells, ownHeader, opening, times]);

  if (!shown) return null;
  const [title, whose] = viewNames(shown);
  return (
    <section aria-label={shown.item.title} className="relative flex h-full min-h-0 flex-col">
      {beside ? null : ownHeader ? (
        <div
          data-tauri-drag-region
          className="absolute inset-x-0 top-0 z-10 flex h-11 items-center justify-end pr-[120px] pl-4"
        >
          {!official(shown.plugin) && <WhoseView said={fill("pluginSheetBy", shown.plugin.name)} />}
        </div>
      ) : (
        <header className="flex items-baseline gap-2 px-6 pt-5 pb-3">
          <h1 className="text-[27px] leading-tight font-semibold -tracking-[0.02em] text-ink">
            {title}
          </h1>
          {whose && <span className="text-[12.5px] text-faint">{whose}</span>}
        </header>
      )}
      {stopped && (
        <div className="flex flex-1 items-center justify-center p-8">
          <div className="max-w-[420px] text-center" role="alert">
            <p className="text-[13px] font-semibold text-ink">
              {fill("pluginViewStopped", shown.plugin.name)}
            </p>
            <button
              type="button"
              onClick={() => setTimes((one) => one + 1)}
              className="mt-4 rounded-[10px] border border-line px-3 py-1.5 text-[12.5px] text-soft hover:bg-hover hover:text-ink"
            >
              {t("pluginViewAgain")}
            </button>
          </div>
        </div>
      )}
      <div className={stopped ? "hidden" : "relative min-h-0 flex-1"}>
        <div ref={into} className="h-full" />
        <ViewLoading key={`${owner?.id}/${entry}/${times}`} busy={busy} />
        {covered && opening === "until-asked" && <ViewCover view={shown.item} header={ownHeader} />}
      </div>
    </section>
  );
}
