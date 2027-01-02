import { useEffect, useRef, useState } from "react";
import type { CardChangedArgs, CardThing, PluginCardAhead } from "tisty-api";
import { AGENTS_CHANGED } from "../agentsSync";
import { copied } from "../api/app";
import { onFocused } from "../api/events";
import { type MountedCard, pluginCardPlace } from "../api/pluginCards";
import type { OpenPlugin } from "../api/pluginOpened";
import {
  pluginPlacedAt,
  pluginPlacedGoing,
  pluginPlacedPause,
  pluginPlacedShow,
} from "../api/pluginPlaces";
import { pluginCopy } from "../api/plugins";
import { fill, t } from "../locales";
import type { Choice } from "../ui/Menu";
import type { Anchor } from "../ui/menuKeys";
import PlaceMenu from "../ui/PlaceMenu";
import { writesAgents, writesHooks } from "./asking/agentsProposing";
import { settlesChanges } from "./asking/changesAsking";
import { settlesDrafts } from "./asking/draftsAsking";
import { proposes } from "./asking/linkedProposing";
import { RUN_METHOD, runs, TRY_METHOD } from "./asking/processAsking";
import { marksHooks } from "./calls/agents/agentsMarking";
import { syncsAgents } from "./calls/agents/agentsSyncing";
import { heightOf, keepHeight } from "./calls/interface/cards";
import { textLinks } from "./door/families";
import { reads } from "./door/methods";
import { COPY_METHOD, copies, opens } from "./door/opening";
import { type Ahead, allAhead, allowedOf, ofItsDocument } from "./kept/ahead";
import { sized } from "./kept/block";
import { type Bridge, ungranted } from "./kept/bridge";
import { type Hand, handless, handWhile, oneGesture } from "./kept/gesture";
import type { Method } from "./kept/method";
import { DRAFTS } from "./kept/methodPermissions";
import { offered } from "./kept/offered";
import { useHosted } from "./kept/opened";
import { saidBy } from "./kept/painting";
import { BridgeRefusal } from "./kept/refusal";
import { mountPlugin } from "./running/frame";
import { usePageHeld } from "./running/pageHeld";
import { picturesBrought } from "./running/picturesBrought";

export const CARD_CHANGED = "card.changed";
export const CARD_RESIZE = "card.resize";
export const CARD_OPEN_MENU = "card.openMenu";
export const CARD_COPY_PATH = "card.copyPath";
export const CARD_SET_EDITING = "card.setEditing";
const CARDS = "ui.cards";
const TOLD_TIMEOUT_MS = 2_000;
export const FRESH_MS = 1_000;
const MENU_GAP = 4;
const TALLEST = 2_400;

interface Props {
  readonly file: string;
  readonly mounted: MountedCard;
  readonly locked: boolean;
  readonly editing: boolean;
  // Rows of Tisty's own lie right above, in the box the card goes on with.
  readonly rowsAbove: boolean;
  // How the files of the document stand: another one, and the card is told to look again.
  readonly stands: string;
  // Keeps the words not saved yet, before a call of the card that writes.
  readonly onBefore: () => Promise<unknown>;
  readonly onWritten: () => void;
  // Every place of the document, by its whole path.
  readonly places: readonly string[];
  readonly onMenu: (place: string, at: Anchor) => void;
  /** Opens the document to be written in, or leaves it; without it, nobody writes it here. */
  readonly onEdit?: ((on: boolean) => void) | undefined;
  readonly onFailed: () => void;
  /** What the person chose in a menu of the card could not be done. */
  readonly onTrouble: (problem: unknown) => void;
  /** Out of sight after its document was left: it hears of nothing until it stands again. */
  readonly asleep?: boolean;
  /** Once it said how tall it is, and each time it says so again. */
  readonly onDrawn?: (() => void) | undefined;
}

const done = (said: unknown): boolean => (said as { answer?: unknown } | null)?.answer === "done";

const AGENT_PLACE: CardThing = "agent-place";

const pathAsked = (args: unknown): string => {
  const { kind, path } = (args ?? {}) as { kind?: unknown; path?: unknown };
  if (kind !== AGENT_PLACE || typeof path !== "string") throw new BridgeRefusal("invalid");
  return path;
};

/** What is in a place of the plugin, with the whole path only the person sees. */
interface Within {
  readonly place: string;
  readonly file: string | null;
  readonly path: string;
  readonly at: Anchor;
  /** What the mirrors of the plugin take to that place, when any goes there. */
  readonly going: { readonly title: string; readonly paused: boolean } | null;
}

type Pointed = { readonly path: string } | { readonly place: string; readonly file: string | null };

const THE_PLACE_ITSELF = ".";

/** What it points at: a place of the document, or what is in one the person chose for the plugin. */
const pointedAt = ({ speaksNext }: OpenPlugin, args: unknown): Pointed => {
  const { kind, path, place = null } = (args ?? {}) as Record<string, unknown>;
  const chosen = speaksNext === true && kind === "place";
  if (!chosen && place === null) return { path: pathAsked(args) };
  if (!chosen || typeof place !== "string" || typeof path !== "string")
    throw new BridgeRefusal("invalid");
  return { place, file: path === THE_PLACE_ITSELF ? null : path };
};

const editingAsked = (args: unknown): boolean => {
  const { on } = (args ?? {}) as { on?: unknown };
  if (typeof on !== "boolean") throw new BridgeRefusal("invalid");
  return on;
};

const menuAsked = (plugin: OpenPlugin, args: unknown) => {
  const { x, y } = (args ?? {}) as { x?: unknown; y?: unknown };
  if (!Number.isFinite(x) || !Number.isFinite(y)) throw new BridgeRefusal("invalid");
  return { asked: pointedAt(plugin, args), x: x as number, y: y as number };
};

// Kept within what is seen of the card, so a page never puts a menu of Tisty over something else, or out of sight.
const pointIn = (frame: HTMLElement, x: number, y: number): Anchor => {
  const box = frame.getBoundingClientRect();
  const within = (n: number, from: number, to: number, seen: number) =>
    Math.max(Math.max(from, 0), Math.min(n, to, seen));
  const left = within(box.left + x, box.left, box.right, window.innerWidth);
  const top = within(box.top + y, box.top, box.bottom, window.innerHeight);
  return { x: left, y: top + MENU_GAP, top, right: left };
};

export default function PluginCard(props: Props) {
  const { file, mounted, locked, editing, rowsAbove, stands, asleep = false } = props;
  const into = useRef<HTMLDivElement>(null);
  const [menu, setMenu] = useState<Within | null>(null);
  const owner = useHosted().plugins.find((one) => one.id === mounted.plugin);
  const card = owner && offered(owner).cards?.find((one) => one.id === mounted.card);
  const now = useRef(props);
  now.current = props;
  const told = useRef<CardChangedArgs>({ doc: file, locked, editing, rowsAbove });
  told.current = { doc: file, locked, editing, rowsAbove };
  const bridge = useRef<Bridge | null>(null);
  const ahead = useRef<Ahead | null>(null);
  const { runs: runsAs, held } = usePageHeld(owner);
  const title = card?.title;
  const asksAhead = useRef<readonly PluginCardAhead[]>([]);
  asksAhead.current = card?.ahead ?? [];

  // biome-ignore lint/correctness/useExhaustiveDependencies: another document is another page, though a ref tells it
  useEffect(() => {
    const room = into.current;
    const may = held.current;
    if (!may || !room) return;
    const owner = may.plugin;
    let here = true;
    const gesture = oneGesture();
    const hand = handWhile(() => here, gesture);
    const whose = { plugin: owner.id, card: mounted.card };
    const stood = (height: number) => {
      room.toggleAttribute("data-empty", height === 0);
      mount.frame.tabIndex = height === 0 ? -1 : 0;
    };
    const size = sized(() => mount.frame, undefined, 0, TALLEST);
    // What a call writes is judged on what is on disk, so the words not saved yet go there first.
    const kept = () => {
      ahead.current?.stop();
      return now.current.onBefore().catch(() => {
        throw new BridgeRefusal("failed");
      });
    };
    // Out of sight it asks nothing, not even with the yes the person gave before leaving.
    const seen = handWhile(() => here && !now.current.asleep, gesture);
    const asking: Hand = {
      ...hand,
      claimToAsk: async () => {
        const claim = await seen.claimToAsk();
        if (claim) await kept();
        return claim;
      },
    };
    const methods: Record<string, Method> = {
      ...picturesBrought(reads(owner.id, hand), gesture),
      ...opens(owner.id, () => here, hand),
      ...textLinks(owner, hand, () => here),
      ...copies(owner.id, () => here, hand),
    };
    for (const name of Object.keys(DRAFTS)) {
      const method = methods[name];
      methods[name] = { ...method, run: (...asked) => kept().then(() => method.run(...asked)) };
    }
    const asks = {
      ...proposes(owner, asking),
      ...settlesChanges(owner, asking),
      ...writesAgents(owner, asking),
      ...writesHooks(owner, asking),
      ...settlesDrafts(owner, asking),
      ...syncsAgents(owner, asking),
    };
    // Neither a run nor a mark writes in the document, so whoever is writing in it goes on.
    const { [RUN_METHOD]: script, [TRY_METHOD]: hook } = runs(owner, asking);
    Object.assign(methods, { [TRY_METHOD]: hook }, owner.speaksNext && { [RUN_METHOD]: script });
    Object.assign(methods, marksHooks(owner, hand));
    for (const [name, method] of Object.entries(asks))
      methods[name] = {
        ...method,
        run: async (...asked) => {
          const said = await method.run(...asked);
          if (here && done(said)) now.current.onWritten();
          return said;
        },
      };
    methods[CARD_RESIZE] = {
      permission: CARDS,
      run: async (args) => {
        const sized = await size(args);
        const height = Number.parseFloat(mount.frame.style.height) || 0;
        stood(height);
        keepHeight(whose, file, height);
        if (here) now.current.onDrawn?.();
        return sized;
      },
    };
    const passedOn = (error: unknown): never => {
      throw saidBy(error);
    };
    const pressed = async (find: () => Promise<string | null>): Promise<string> => {
      const claim = await hand.claim();
      if (!claim) throw handless();
      const place = await find();
      if (place === null) throw new BridgeRefusal("missing");
      if (!claim()) throw handless();
      return place;
    };
    const whole = (asked: Pointed) =>
      "path" in asked
        ? pluginCardPlace(asked.path, now.current.places)
        : pluginPlacedAt(owner.id, asked.place, asked.file).catch(passedOn);
    methods[CARD_COPY_PATH] = {
      permission: CARDS,
      run: async (args) => {
        const asked = pointedAt(owner, args);
        if (!grants.has(COPY_METHOD))
          throw new BridgeRefusal("denied", { data: { lacks: ungranted(COPY_METHOD, owner.off) } });
        const place = await pressed(() => whole(asked));
        await pluginCopy(owner.id, { text: place }).catch(passedOn);
        return null;
      },
    };
    methods[CARD_OPEN_MENU] = {
      permission: CARDS,
      run: async (args) => {
        const { asked, x, y } = menuAsked(owner, args);
        const path = await pressed(() => whole(asked));
        const at = pointIn(mount.frame, x, y);
        if ("path" in asked) {
          now.current.onMenu(path, at);
          return null;
        }
        // One that cannot be told is a menu with no pause, not one that never opens.
        const going = await pluginPlacedGoing(owner.id, asked.place).catch(() => null);
        if (here && !now.current.asleep) setMenu({ ...asked, path, at, going });
        return null;
      },
    };
    methods[CARD_SET_EDITING] = {
      permission: CARDS,
      run: async (args) => {
        const on = editingAsked(args);
        if (!now.current.onEdit) throw new BridgeRefusal("locked");
        const claim = await hand.claim();
        if (!claim?.()) throw handless();
        now.current.onEdit?.(on);
        return null;
      },
    };
    const grants = may.grants;
    const allowed = allowedOf(asksAhead.current, methods, grants, ({ method }) =>
      ofItsDocument(method, file),
    );
    const early = allAhead(methods, allowed, FRESH_MS);
    ahead.current = early;
    const mount = mountPlugin(
      room,
      { id: owner.id, page: "card", entry: mounted.entry, hears: owner.hears, card: told.current },
      {
        methods: early.methods,
        grants,
        off: may.off,
        onPermission: may.onPermission,
        acting: () => here && gesture.recent(),
        hand,
        onActed: gesture.made,
        onStopped: () => {
          if (here) now.current.onFailed();
        },
      },
    );
    const { frame } = mount;
    const last = heightOf(whose, file);
    frame.className = "block w-full border-0";
    frame.style.height = `${last}px`;
    stood(last);
    bridge.current = mount.bridge;
    return () => {
      here = false;
      setMenu(null);
      bridge.current = null;
      ahead.current = null;
      early.stop();
      mount.stop();
    };
  }, [runsAs, mounted.card, mounted.entry, file]);

  useEffect(() => {
    const frame = into.current?.querySelector("iframe");
    if (frame && title) frame.title = title;
  }, [title, runsAs, mounted.card, mounted.entry, file]);

  useEffect(() => {
    if (asleep) setMenu(null);
  }, [asleep]);

  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (asleep) return;
    ahead.current?.stop();
    tell(bridge.current, told.current);
  }, [locked, editing, rowsAbove, stands, asleep]);

  useEffect(() => {
    const again = () => {
      if (now.current.asleep) return;
      ahead.current?.stop();
      tell(bridge.current, told.current);
    };
    window.addEventListener(AGENTS_CHANGED, again);
    // What an assistant used, or ran, changes with no event of Tisty's. The window's own focus, and not the page's,
    // which also comes each time it moves out of the card.
    const back = onFocused(again);
    return () => {
      window.removeEventListener(AGENTS_CHANGED, again);
      void back.then((off) => off()).catch(() => undefined);
    };
  }, []);

  if (!owner) return null;
  const choicesOf = ({ place, file, path, going }: Within): Choice[] => [
    {
      key: "copy",
      label: t("pluginPlaceCopy"),
      glyph: "copy",
      onPick: () => void copied(path).catch(props.onTrouble),
    },
    {
      key: "show",
      label: t("pluginPlaceShow"),
      glyph: "folder",
      onPick: () => void pluginPlacedShow(owner.id, place, file).catch(props.onTrouble),
    },
    ...(going
      ? [
          {
            key: "turn",
            label: fill(going.paused ? "agentResume" : "agentPause", going.title),
            glyph: going.paused ? "refresh" : "pause",
            onPick: () =>
              void pluginPlacedPause(owner.id, place, !going.paused).catch(props.onTrouble),
          } satisfies Choice,
        ]
      : []),
  ];
  return (
    <>
      <div
        ref={into}
        data-card={mounted.card}
        data-empty=""
        className={rowsAbove ? "" : "mt-3 data-[empty]:mt-0"}
      />
      {menu && (
        <PlaceMenu
          at={menu.at}
          path={menu.path}
          choices={choicesOf(menu)}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}

function tell(bridge: Bridge | null, told: CardChangedArgs) {
  if (bridge && !bridge.stopped)
    void bridge.call(CARD_CHANGED, told, TOLD_TIMEOUT_MS).catch(() => undefined);
}
