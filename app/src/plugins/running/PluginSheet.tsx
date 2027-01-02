import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import type { OpenPlugin } from "../../api/pluginOpened";
import type { Mounted } from "../../api/pluginSheets";
import type { HandAt } from "../../api/plugins";
import { fill, t } from "../../locales";
import { handsOver, queued, within } from "../../saving";
import { textLinks } from "../door/families";
import { reads } from "../door/methods";
import { copies, opens, wentBy } from "../door/opening";
import { type Bridge, CALL_TIMEOUT_MS } from "../kept/bridge";
import { type Hand, handWhile, oneGesture } from "../kept/gesture";
import { typedIn } from "../kept/hand";
import type { Method, Methods } from "../kept/method";
import { WRITES } from "../kept/methodPermissions";
import { useHosted } from "../kept/opened";
import { BridgeRefusal } from "../kept/refusal";
import { mountPlugin } from "./frame";
import { PING_METHOD } from "./health";
import { usePageHeld } from "./pageHeld";
import { picturesBrought } from "./picturesBrought";
import { holdOn } from "./sheetHold";
import { keepsFocus, outOfSight } from "./sheetLeaving";

export const SHEET_CHANGED = "sheet.changed";
export const SHEET_HOLD = "sheet.hold";
const SHEET_TIMEOUT_MS = 2_000;
// For what a page already gone had sent.
const ON_THEIR_WAY_MS = 150;

// Its days are changed one by one, so there is no whole text of it to hold.
const DIARY = "diary";

const unfit: Method["run"] = async () => {
  throw new BridgeRefusal("unfit");
};

const sheetPermission = (plugin: string, kind: string): string =>
  kind.startsWith(`${plugin}/`) ? "ui.sheets" : "ui.sheets-others";

// What a sheet asked to write and has not ended, so whoever opens the document next reads it all. Its tasks wait their
// own turn, which may be long, and hold no document.
const underWay = () => {
  const going = new Set<Promise<unknown>>();
  return {
    add: (work: Promise<unknown>) => {
      going.add(work);
      const over = () => going.delete(work);
      work.then(over, over);
    },
    ended: () => Promise.allSettled([...going]),
  };
};

const useOwner = (id: string) => useHosted().plugins.find((one) => one.id === id);

interface BorderProps {
  readonly plugin: string;
  readonly plain: boolean;
  /** A card always shows its file: Markdown is only where the card failed, and whose card it is stays said. */
  readonly always?: boolean;
  readonly onTurn: (plain: boolean) => void;
  /** Who may read it, for a type that has a door. */
  readonly children?: ReactNode;
  /** Last, for what it opens takes a line of its own under the rest. */
  readonly shared?: ReactNode;
}

export function SheetBorder({
  plugin,
  plain,
  always = false,
  onTurn,
  children,
  shared,
}: BorderProps) {
  const name = useOwner(plugin)?.name ?? plugin;
  const turns = plain || !always;
  return (
    <div
      data-sheet-border
      className="flex shrink-0 flex-wrap items-center justify-end gap-x-3 px-4 pb-1 text-[11.5px] text-faint"
    >
      {children}
      {!plain && <span className="min-w-0 truncate">{fill("pluginSheetBy", name)}</span>}
      {turns && (
        <button
          type="button"
          onClick={() => onTurn(!plain)}
          className="shrink-0 rounded-md px-2 py-1 text-accent hover:bg-hover"
        >
          {plain ? fill("pluginSheetWith", name) : t("pluginSheetPlain")}
        </button>
      )}
      {shared}
    </div>
  );
}

interface Props {
  readonly file: string;
  readonly mounted: Mounted;
  readonly body: string;
  /** How many times the window saved the document by itself, as it does with what a crash left. */
  readonly saved?: number;
  readonly onFailed: (name: string) => void;
  readonly deletesEntries: (plugin: OpenPlugin, at: HandAt, hand: Hand) => Methods;
}

export default function PluginSheet({
  file,
  mounted,
  body,
  saved = 0,
  onFailed,
  deletesEntries,
}: Props) {
  const into = useRef<HTMLDivElement>(null);
  const owner = useOwner(mounted.plugin);
  const { kind, entry } = mounted;
  const { sheet } = mounted;
  const page = sheet.doc;
  const told = useRef(sheet);
  told.current = sheet;
  const gone = useRef(onFailed);
  gone.current = onFailed;
  const bridge = useRef<Bridge | null>(null);
  const framed = useRef<HTMLIFrameElement | null>(null);
  const answers = useRef(false);
  const { runs, held } = usePageHeld(owner);

  // Before the place it stands in goes: a frame taken out of the page drops the keys it had not got to.
  // biome-ignore lint/correctness/useExhaustiveDependencies: with the frame the effect below mounts
  useLayoutEffect(
    () => () => {
      if (framed.current) answers.current = outOfSight(framed.current);
    },
    [runs, kind, entry, page],
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: another document is another page, though a ref tells it
  useEffect(() => {
    const may = held.current;
    if (!may || !into.current) return;
    const owner = may.plugin;
    let here = true;
    const gesture = oneGesture();
    const hand = handWhile(() => here, gesture);
    const methods: Record<string, Method> = {
      ...picturesBrought(reads(owner.id, hand), gesture),
    };
    const went = wentBy(methods);
    const at = { kind, doc: page };
    typedIn(methods, at, gesture);
    Object.assign(
      methods,
      deletesEntries(owner, at, hand),
      opens(owner.id, () => here, hand, went),
      textLinks(owner, hand, () => here),
      copies(owner.id, () => here, hand),
    );
    const permission = sheetPermission(owner.id, kind);
    const hold =
      kind === DIARY
        ? null
        : holdOn(
            {
              plugin: owner.id,
              doc: page,
              file,
              writable: () => told.current.writable,
              typed: async () => {
                const when = await gesture.when();
                return when === undefined ? undefined : { ...at, at: when };
              },
            },
            methods,
          );
    methods[SHEET_HOLD] = { permission, run: hold ? hold.say : unfit };
    const going = underWay();
    const mount = mountPlugin(
      into.current,
      { id: owner.id, page: "sheet", entry, hears: owner.hears, sheet: told.current },
      {
        methods,
        grants: may.grants,
        off: may.off,
        onPermission: may.onPermission,
        acting: () => here && gesture.recent(),
        away: () => !here,
        hand,
        onActed: gesture.made,
        onLined: (work, method) => {
          if (!(method in WRITES)) going.add(work);
        },
        onStopped: (fault) => {
          if (here && fault) gone.current(owner.name);
        },
      },
    );
    const { frame } = mount;
    // Its name is for a screen reader: as a title it would float over the whole sheet.
    frame.removeAttribute("title");
    frame.setAttribute("aria-label", owner.name);
    frame.className = "h-full w-full border-0";
    bridge.current = mount.bridge;
    framed.current = frame;
    // Closing Tisty hears every key the page had waiting; a page too busy to answer keeps nobody in.
    const offered = handsOver({
      open: () => true,
      handed: () =>
        within(mount.bridge.call(PING_METHOD, {}, SHEET_TIMEOUT_MS), SHEET_TIMEOUT_MS).then(
          () => true,
          () => true,
        ),
    });
    return () => {
      here = false;
      offered();
      bridge.current = null;
      framed.current = null;
      const away = keepsFocus(frame, () => false);
      // Its answer comes after every key it had waiting and every word it had sent.
      const patience = answers.current ? SHEET_TIMEOUT_MS : ON_THEIR_WAY_MS;
      // Each wait ends by itself: the bridge's own stands still while a question of the plugin is open.
      const lastWords = within(mount.bridge.call(PING_METHOD, {}, patience), patience)
        .catch(() => undefined)
        .then(() => within(going.ended(), CALL_TIMEOUT_MS))
        .catch(() => undefined)
        .finally(() => {
          away();
          mount.stop();
        })
        // The page goes, what it asked to write does not: whoever opens the document next reads all of it.
        .then(going.ended);
      if (hold) hold.close(lastWords);
      else void queued(file, () => lastWords);
    };
  }, [runs, kind, entry, page]);

  const first = useRef(true);
  const said = JSON.stringify(sheet);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const now = bridge.current;
    if (now && !now.stopped)
      void now.call(SHEET_CHANGED, told.current, SHEET_TIMEOUT_MS).catch(() => undefined);
  }, [said, body, saved]);

  if (!owner) return null;
  return <div ref={into} className="min-h-0 flex-1" />;
}
