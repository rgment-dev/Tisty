import { useEffect, useRef, useState } from "react";
import type { FolderChangedArgs } from "tisty-api";
import { AGENTS_CHANGED } from "../agentsSync";
import { onFocused } from "../api/events";
import { fill } from "../locales";
import { reads } from "./door/methods";
import {
  type FolderKept,
  type FolderPlace,
  openAsked,
  pageOf,
  pageStands,
  takeOpen,
  toldAs,
  useOpenAsked,
} from "./folders";
import { useFolderWays } from "./folderWays";
import { mountPlugin } from "./frame";
import type { Bridge } from "./kept/bridge";
import type { PluginFrame } from "./kept/frame";
import { handWhile, oneGesture } from "./kept/gesture";
import { official } from "./kept/opened";
import { BridgeRefusal } from "./kept/refusal";
import { pageMethods } from "./pageMethods";
import { picturesBrought } from "./picturesBrought";
import { PING_METHOD } from "./running/health";
import { OPENS_WITHIN_MS } from "./running/PluginStage";
import { usePageHeld } from "./running/pageHeld";
import { settling } from "./running/settling";
import ViewLoading from "./running/ViewLoading";
import WhoseView from "./running/WhoseView";
import { AGENTS_AT } from "./stands";

export const FOLDER_CHANGED = "folder.changed";
const TOLD_TIMEOUT_MS = 2_000;

/** What the window says when something in that folder changes and no document of it does. */
const CHANGES: Readonly<Partial<Record<FolderPlace, string>>> = { [AGENTS_AT]: AGENTS_CHANGED };

interface Props {
  readonly root: FolderPlace;
  readonly kept: FolderKept;
  /** Its id, or null while it is not made. */
  readonly folder: string | null;
  readonly onFailed: () => void;
}

/** Its own code failed before it drew anything, though the page still answers. */
const isBlank = (why: unknown): boolean =>
  why instanceof BridgeRefusal && why.theirs?.message === "failed";

const tell = (bridge: Bridge, told: FolderChangedArgs) => {
  if (!bridge.stopped)
    void bridge.call(FOLDER_CHANGED, told, TOLD_TIMEOUT_MS).catch(() => undefined);
};

/** What shows on opening a folder that a plugin shows with a page. */
export default function PluginFolder({ root, kept, folder, onFailed }: Props) {
  const { plugin, tree } = kept;
  const into = useRef<HTMLDivElement>(null);
  const mounted = useRef<PluginFrame | null>(null);
  const [busy, setBusy] = useState(true);
  const named = toldAs(root, folder, useFolderWays().chosen);
  const at = useRef(named);
  at.current = named;
  const fails = useRef(onFailed);
  fails.current = onFailed;
  const entry = tree.page;
  const { runs: runsAs, held } = usePageHeld(plugin);

  // biome-ignore lint/correctness/useExhaustiveDependencies: the plugin that only changed its words keeps its page
  useEffect(() => {
    const room = into.current;
    const may = held.current;
    if (!entry || !room || !may) return;
    const mine = may.plugin;
    const page = pageOf({ plugin: mine, tree });
    let here = true;
    const gesture = oneGesture();
    const hand = handWhile(() => here, gesture);
    setBusy(true);
    const settled = settling(picturesBrought(reads(mine.id, hand), gesture), () =>
      look(() => {
        pageStands(root, page, true);
        setBusy(false);
      }),
    );
    const late = setTimeout(() => {
      setBusy(false);
      look();
    }, OPENS_WITHIN_MS);
    const falls = () => {
      pageStands(root, page, false);
      fails.current();
    };
    const mount = mountPlugin(
      room,
      {
        id: mine.id,
        page: "folder",
        entry,
        hears: mine.hears,
        folder: () => ({ folder: at.current, open: takeOpen(root) }),
      },
      {
        methods: { ...settled.methods, ...pageMethods(mine, () => here, hand) },
        grants: may.grants,
        off: may.off,
        onPermission: may.onPermission,
        acting: () => here && gesture.recent(),
        hand,
        onActed: gesture.made,
        onStopped: (fault) => {
          if (here && fault) falls();
        },
      },
    );
    mounted.current = mount;
    mount.frame.className = "h-full w-full border-0";
    // As a title it would float over the whole page.
    mount.frame.setAttribute("aria-label", tree.folder?.title ?? mine.name);
    // Asked as it loads, once it has read what it shows, and a last time: its code may break at any of them. Any other
    // answer, a refusal too, means it is there.
    const look = (stands?: () => void) =>
      void mount.bridge.call(PING_METHOD, null, OPENS_WITHIN_MS).then(
        () => here && stands?.(),
        (why: unknown) => {
          if (!here || mount.bridge.stopped) return;
          if (!mount.bridge.heard || isBlank(why)) falls();
          else stands?.();
        },
      );
    mount.frame.addEventListener("load", () => look(settled.loaded), { once: true });
    return () => {
      here = false;
      mounted.current = null;
      clearTimeout(late);
      settled.stop();
      mount.stop();
    };
  }, [runsAs, entry, root]);

  // Before its page is there, all of it goes with the hello.
  const again = useRef(() => {});
  again.current = () => {
    if (mounted.current?.loaded)
      tell(mounted.current.bridge, { folder: at.current, open: takeOpen(root) });
  };

  const first = useRef(true);
  // Made or gone, the page is told.
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    again.current();
  }, [named]);

  const asked = useOpenAsked(root);
  useEffect(() => {
    if (asked !== null && openAsked(root) !== null) again.current();
  }, [asked, root]);

  useEffect(() => {
    const changed = () => again.current();
    const said = CHANGES[root];
    if (said) window.addEventListener(said, changed);
    const back = onFocused(changed);
    return () => {
      if (said) window.removeEventListener(said, changed);
      void back.then((off) => off()).catch(() => undefined);
    };
  }, [root]);

  // Left before it was told, it is not opened at that the next time. Not at once: React may put it straight back.
  const left = useRef(false);
  useEffect(() => {
    left.current = false;
    return () => {
      left.current = true;
      queueMicrotask(() => {
        if (left.current) takeOpen(root);
      });
    };
  }, [root]);

  return (
    <section
      aria-label={tree.folder?.title ?? plugin.name}
      className="relative flex h-full min-h-0 flex-col"
    >
      <div
        data-tauri-drag-region
        className="absolute inset-x-0 top-0 z-10 flex h-11 items-center justify-end pr-[120px] pl-4"
      >
        {!official(plugin) && <WhoseView said={fill("pluginSheetBy", plugin.name)} />}
      </div>
      <div className="relative min-h-0 flex-1">
        <div ref={into} className="h-full" />
        <ViewLoading busy={busy} />
      </div>
    </section>
  );
}
