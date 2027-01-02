import { useCallback, useEffect, useRef, useState } from "react";
import { onFocused, onTold, tellWindows } from "../api/events";
import type { OpenPlugin } from "../api/pluginOpened";
import { pluginLoaded, pluginLoading, pluginsOpened } from "../api/pluginStart";
import { pluginCaptured, pluginsOpen } from "../api/plugins";
import PluginAsking from "../ui/PluginAsking";
import PluginPassing from "../ui/PluginPassing";
import PluginSending from "../ui/PluginSending";
import { PluginSheetAsk } from "../ui/PluginSheets";
import { writesAgents, writesHooks } from "./asking/agentsProposing";
import { settlesChanges } from "./asking/changesAsking";
import { settlesDrafts } from "./asking/draftsAsking";
import { asksTargets, takenBack } from "./asking/linkedAsking";
import { proposes } from "./asking/linkedProposing";
import PluginUndo from "./asking/PluginUndo";
import { runs } from "./asking/processAsking";
import { offered } from "./asking/undoing";
import { importsAgents } from "./calls/agents/agentsImporting";
import { marksHooks } from "./calls/agents/agentsMarking";
import { syncsAgents } from "./calls/agents/agentsSyncing";
import { useThemeChosen, wearTheme } from "./calls/interface/theming";
import { notices } from "./calls/notices/notices";
import PluginRunning from "./calls/scripts/PluginRunning";
import { rounds } from "./calls/syncing/rounds";
import { nextMethods, textLinks } from "./door/families";
import { reads } from "./door/methods";
import {
  opens,
  type Section,
  setOpener,
  setSectionOpener,
  setViewOpener,
  withinReach,
} from "./door/opening";
import { CALL_TIMEOUT_MS } from "./kept/bridge";
import {
  CAPTURE_METHOD,
  type CaptureEnded,
  type CaptureHanded,
  endedAs,
  notKept,
} from "./kept/captures";
import { type FolderPlace, setPageOpener } from "./kept/folders";
import { seeFolderWays, setFoldersTeller } from "./kept/folderWays";
import type { PluginFrame } from "./kept/frame";
import { type Gesture, handOf, oneGesture } from "./kept/gesture";
import { forgetItems, readItems } from "./kept/items";
import { lookAgain, tellsChange } from "./kept/lacking";
import { type GroupShown, groupsDrawn, setGroups } from "./kept/linksSeen";
import { COMMAND_METHOD, openPlugins, setOpen, setRunner, useHosted } from "./kept/opened";
import { setProviders } from "./kept/providing";
import { BridgeRefusal } from "./kept/refusal";
import { seeAgentsWork } from "./kept/seeingAgentsWork";
import { seeWays } from "./kept/sheets";
import { CHOSEN, isOf } from "./kept/stands";
import type { Found, Thing } from "./kept/things";
import { readTrees } from "./kept/trees";
import { OPENING_MS } from "./kept/waits";
import { wake } from "./kept/waking";
import { openedWith } from "./running/carrying";
import { mountPlugin } from "./running/frame";
import { hearsFalls, reopened, stopAll } from "./running/health";
import { ownPlace } from "./running/homes";
import { answersKeys } from "./running/keyed";
import { onPressed, openPressed } from "./running/noticePressed";
import { useNoticing } from "./running/noticing";
import {
  inTheBack,
  madeOf,
  opensFirst,
  opensWhenAsked,
  sleeps,
  usedAtOf,
  useOnDemand,
} from "./running/onDemand";
import { FOLDER_CHANGED } from "./running/PluginFolder";
import PluginShut from "./running/PluginShut";
import PluginsHeld from "./running/PluginsHeld";
import PluginWrote from "./running/PluginWrote";
import { type PageHeld, pageHeld } from "./running/pageHeld";
import { useRinging } from "./running/ringing";
import { useShaping } from "./running/shaping";
import { started } from "./running/starting";
import { tended } from "./running/tended";
import { useSleepers } from "./running/useSleepers";
import { wentSeen } from "./running/went";
import { backAgain } from "./running/whereabouts";
import { told, toldDoc } from "./running/wrote";

const FOLDER_TOLD_TIMEOUT_MS = 2_000;

interface Props {
  readonly load?: () => Promise<readonly OpenPlugin[]>;
  readonly onOpen?: (asked: Thing) => Found | undefined;
  readonly onView?: (plugin: string, view: string, beside?: boolean) => void;
  readonly onFolder?: (root: FolderPlace) => void;
  readonly onSettings?: (section: Section) => void;
  readonly groups?: () => readonly GroupShown[];
}

// A start that could not be written down goes on all the same: what is lost is a hint for the next one.
const noted = <T,>(work: Promise<T>): Promise<T | undefined> => work.catch(() => undefined);

interface Kept {
  readonly frame: PluginFrame;
  // What its frame goes on with, and where it loaded: the same, and the frame stays.
  made: string;
  readonly place: string | undefined;
  readonly gesture: Gesture;
  readonly held: PageHeld;
}

// Cut off without an answer: the plugin may have done what it was asked, so nobody says it did not.
const unanswered = (error: unknown): boolean =>
  error instanceof BridgeRefusal && (error.code === "timeout" || error.code === "stopped");

// The main page of each plugin with commands runs here, out of sight, and answers them.
export default function PluginHost({
  load = pluginsOpen,
  onOpen,
  onView,
  onFolder,
  onSettings,
  groups,
}: Props) {
  const keep = useRef<HTMLDivElement>(null);
  const opened = useRef(onOpen);
  opened.current = onOpen;
  const viewed = useRef(onView);
  viewed.current = onView;
  const foldered = useRef(onFolder);
  foldered.current = onFolder;
  const sectioned = useRef(onSettings);
  sectioned.current = onSettings;
  const grouped = useRef(groups);
  grouped.current = groups;

  useEffect(() => {
    answersKeys(true);
    setOpener((asked) => opened.current?.(asked));
    setPageOpener((root) => foldered.current?.(root));
    setSectionOpener((section) => sectioned.current?.(section));
    setViewOpener((plugin, view, beside) => viewed.current?.(plugin, view, beside));
    setGroups(() => grouped.current?.() ?? []);
    return () => {
      answersKeys(false);
      setOpener(null);
      setPageOpener(null);
      setSectionOpener(null);
      setViewOpener(null);
      setGroups(null);
    };
  }, []);

  useEffect(groupsDrawn);

  useEffect(() => {
    const heard = onFocused(() => void lookAgain());
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(
    () =>
      onPressed((plugin, open) => {
        void openPressed(plugin, open, (id, view) => viewed.current?.(id, view));
      }),
    [],
  );

  const { plugins, loaded } = useHosted();
  useEffect(() => {
    void seeWays(plugins).catch(() => undefined);
    void seeFolderWays().catch(() => undefined);
  }, [plugins]);
  // The first opening may install one that keeps the folder of the agents.
  useEffect(() => {
    if (loaded) void seeAgentsWork();
  }, [loaded]);
  const wanted = useThemeChosen();
  useEffect(() => {
    wearTheme(plugins);
    return () => wearTheme([]);
  }, [plugins, wanted]);

  const frames = useRef(new Map<string, Kept>());
  const running = useRef(new Map<string, number>());
  const {
    wanted: summoned,
    hold,
    stays,
  } = useOnDemand((id) => usedAtOf(id, frames.current.get(id)?.frame.bridge));
  const placing = useRef(new Map<string, (() => void)[]>());
  const asleep = useRef(new Map<string, string>());
  // While Tisty opens, the plugins whose turn came; null once it opened, when any may run.
  const [turns, setTurns] = useState<ReadonlySet<string> | null>(() => new Set());
  const [allHeld, setAllHeld] = useState(false);

  // Not with a timer: hidden in the tray, this window's run a minute apart.
  const placed = useCallback(async (plugin: string): Promise<Kept | undefined> => {
    if (!frames.current.has(plugin))
      await new Promise<void>((done) => {
        placing.current.set(plugin, [...(placing.current.get(plugin) ?? []), done]);
      });
    return frames.current.get(plugin);
  }, []);

  const page = useCallback((plugin: string) => frames.current.get(plugin)?.frame.bridge, []);
  const opening = useCallback(async (id: string) => (await placed(id))?.frame.bridge, [placed]);
  useSleepers(plugins, turns === null, { hold, opened: opening, now: page });

  useEffect(() => {
    const kept = frames.current;
    const count = (plugin: string, by: number) =>
      running.current.set(plugin, (running.current.get(plugin) ?? 0) + by);
    setRunner(async (plugin, asked) => {
      const waits = openPlugins().some((one) => one.id === plugin && sleeps(one));
      const release = waits ? hold(plugin) : undefined;
      count(plugin, 1);
      try {
        const one = waits ? await placed(plugin) : kept.get(plugin);
        if (!one) throw new BridgeRefusal("stopped");
        const { bridge } = one.frame;
        one.gesture.made();
        const told = await withinReach(plugin, asked);
        const call =
          waits && !bridge.heard
            ? bridge.call(COMMAND_METHOD, told, OPENING_MS)
            : bridge.call(COMMAND_METHOD, told);
        return await tended(plugin, call);
      } finally {
        count(plugin, -1);
        release?.();
      }
    });
    // Of what it is given, its page asks again: that it may no longer read one is not told here.
    setFoldersTeller((id) => {
      const plugin = openPlugins().find((one) => one.id === id);
      if (!plugin?.contributes?.trees?.some((one) => isOf(one, CHOSEN))) return;
      const bridge = kept.get(id)?.frame.bridge;
      if (bridge && !bridge.stopped)
        void bridge
          .call(FOLDER_CHANGED, { folder: null, open: null }, FOLDER_TOLD_TIMEOUT_MS)
          .catch(() => undefined);
      else wake(id);
    });
    setProviders((id) => {
      const frame = kept.get(id)?.frame;
      return frame && !frame.bridge.stopped ? { id, bridge: frame.bridge } : undefined;
    });
    return () => {
      setRunner(null);
      setProviders(null);
      setFoldersTeller(null);
      for (const { frame } of kept.values()) frame.stop();
      kept.clear();
    };
  }, [hold, placed]);

  // What the person kept in a plugin's mode goes to that plugin alone, and how it ended back to the capture that waits.
  // It is no command: it moves the window, asks or syncs nothing.
  useEffect(() => {
    const handed = async ({ plugin, mode, text }: CaptureHanded): Promise<CaptureEnded> => {
      const here = () => openPlugins().some((one) => one.id === plugin);
      // It is open, or its words would not be here: this window still has to read the list that says so.
      if (!here()) await reopened().catch(() => undefined);
      if (!here()) return { how: "off" };
      const release = hold(plugin);
      try {
        const frame = (await placed(plugin))?.frame;
        if (!frame || frame.bridge.stopped) return { how: "off" };
        const within = frame.bridge.heard ? CALL_TIMEOUT_MS : OPENING_MS;
        const asked = frame.bridge.call(CAPTURE_METHOD, { capture: mode, text }, within);
        return endedAs(await tended(plugin, asked));
      } finally {
        release();
      }
    };
    const heard = onTold("pluginCapture", ({ payload }) => {
      void handed(payload)
        .catch((error: unknown) =>
          unanswered(error) ? ({ how: "slow" } as const) : notKept(error),
        )
        .then((ended) => pluginCaptured(payload.ticket, ended))
        .catch(() => undefined);
    });
    const coming = onTold("capturing", ({ payload }) => hold(payload)());
    return () => {
      for (const one of [heard, coming]) void one.then((off) => off()).catch(() => undefined);
    };
  }, [hold, placed]);

  useRinging({ hold, placed });
  useShaping({ hold, placed });
  useNoticing({ hold, placed });

  useEffect(() => {
    const heard = onTold("pluginWanted", ({ payload }) => {
      void backAgain(payload)
        .catch(() => undefined)
        .then(() => tellWindows("pluginTried", payload))
        .catch(() => undefined);
    });
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    const heard = onTold("pluginDoc", ({ payload }) => toldDoc(payload.plugin, payload.doc));
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    const heard = onTold("pluginTask", ({ payload }) => told(payload.plugin, payload.task));
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    const heard = onTold("pluginUndoable", ({ payload }) => offered(payload));
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    const heard = onTold("pluginsChanged", ({ payload: { plugin, taken, stopped } }) => {
      if (plugin && taken) takenBack(plugin, taken);
      if (plugin && stopped) stopAll(plugin);
      void reopened().catch(() => undefined);
    });
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => hearsFalls(), []);

  useEffect(() => {
    const heard = onTold("pluginItems", () => void readItems());
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  // A plugin that left the list takes with it what it changed of its own entries, and its rows in the sidebar.
  useEffect(() => {
    void readItems();
    void readTrees();
  }, [plugins]);

  useEffect(() => {
    const heard = onTold("pluginTrees", () => void readTrees());
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    let live = true;
    // One at a time, each named on disk before it runs: if Tisty goes down, the next start knows with which.
    const inTurn = async (open: readonly OpenPlugin[]) => {
      if (!live) return;
      setOpen(open);
      for (const one of open.filter(
        (each) => inTheBack(each) && (!sleeps(each) || opensFirst(each)),
      )) {
        const { id } = one;
        await noted(pluginLoading(id));
        if (!live) return;
        if (sleeps(one)) hold(id)();
        setTurns((was) => new Set(was).add(id));
        await started(() => frames.current.get(id)?.frame);
        if (!live) return;
        await noted(pluginLoaded());
      }
    };
    setTurns(new Set());
    void openedWith(load)
      .catch((): readonly OpenPlugin[] => [])
      .then(async (open) => {
        // So once the list is in it is known whether what is missing from it was turned off by the person.
        await wentSeen();
        return inTurn(open);
      })
      .finally(() => {
        if (!live) return;
        setTurns(null);
        void noted(pluginsOpened()).then((heldBack) => live && setAllHeld(heldBack === true));
      });
    return () => {
      live = false;
      setOpen(null);
      // A window taken away before it opened is not a start that failed.
      void noted(pluginsOpened());
    };
  }, [load, hold]);

  // The frames follow the open list: one that left it stops, one that came back, was granted anew or was
  // updated starts, and one that only changed its words stays as it is.
  useEffect(() => {
    const onDemand = (one: OpenPlugin) => sleeps(one) || opensWhenAsked(one);
    const here = (one: OpenPlugin) =>
      (inTheBack(one) && !sleeps(one)) ||
      ((summoned.has(one.id) || stays(one.id)) && onDemand(one));
    const wantedNow = new Map(plugins.filter(here).map((one) => [one.id, one]));
    // Stopped while it slept, it starts anew.
    for (const id of [...asleep.current.keys()])
      if (!plugins.some((one) => one.id === id)) asleep.current.delete(id);
    for (const [id, { frame, made }] of [...frames.current]) {
      if (wantedNow.has(id)) continue;
      if (plugins.some((one) => one.id === id && sleeps(one))) asleep.current.set(id, made);
      frame.stop();
      frames.current.delete(id);
    }
    for (const plugin of wantedNow.values()) {
      if (turns && !turns.has(plugin.id)) continue;
      const made = madeOf(plugin);
      const place = ownPlace(plugin.id);
      const before = frames.current.get(plugin.id);
      const had = before?.held.given;
      if (before?.place === place && before?.held.takes(plugin) && !before.frame.bridge.stopped) {
        before.made = made;
        if (before.held.given !== had) tellsChange(plugin.id);
        continue;
      }
      before?.frame.stop();
      if (!keep.current) return;
      const commanded = () => (running.current.get(plugin.id) ?? 0) > 0;
      // One that only slept finds its entries as it left them.
      if (asleep.current.get(plugin.id) !== made) void forgetItems(plugin.id);
      asleep.current.delete(plugin.id);
      const hand = handOf(commanded);
      const gesture = oneGesture(Number.POSITIVE_INFINITY);
      const held = pageHeld(plugin);
      const frame = mountPlugin(
        keep.current,
        { id: plugin.id, page: "main", hears: sleeps(plugin) ? undefined : plugin.hears },
        {
          // Out of sight, a plugin moves the window, asks the person or sets out a round only while one of its commands runs.
          methods: {
            ...reads(plugin.id, hand),
            ...opens(plugin.id, commanded, gesture),
            ...asksTargets(held.plugin, hand),
            ...proposes(held.plugin, hand),
            ...settlesChanges(held.plugin, hand),
            ...writesAgents(held.plugin, hand),
            ...writesHooks(held.plugin, hand),
            ...marksHooks(held.plugin, hand),
            ...settlesDrafts(held.plugin, hand),
            ...importsAgents(held.plugin, hand),
            ...syncsAgents(held.plugin, hand),
            ...runs(held.plugin, hand),
            ...rounds(plugin.id, commanded),
            ...notices(plugin.id),
            ...nextMethods(held.plugin, hand, commanded),
            // One for each command, as any link: the plugin chose where these lead.
            ...textLinks(held.plugin, gesture, commanded),
          },
          grants: held.grants,
          off: held.off,
          onPermission: held.onPermission,
          acting: commanded,
          hand,
        },
      );
      frames.current.set(plugin.id, { frame, made, place, gesture, held });
    }
    for (const [id, waiting] of [...placing.current]) {
      const gone = !plugins.some((one) => one.id === id && onDemand(one));
      if (!gone && !frames.current.has(id)) continue;
      placing.current.delete(id);
      for (const done of waiting) done();
    }
  }, [plugins, turns, summoned, stays]);

  return (
    <>
      <div ref={keep} hidden aria-hidden="true" />
      <PluginUndo />
      <PluginWrote onOpen={(asked) => opened.current?.(asked)} />
      <PluginShut />
      {allHeld && <PluginsHeld />}
      <PluginSheetAsk />
      <PluginRunning />
      <PluginAsking />
      <PluginSending />
      <PluginPassing />
    </>
  );
}
