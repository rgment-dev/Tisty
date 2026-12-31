import type { CommandRunArgs, SettingsSection, TistyMethods, UiCopyArgs } from "tisty-api";
import { copied } from "../../api/app";
import { viewPiece } from "../../api/documents";
import { pluginConfigure } from "../../api/pluginKeeping";
import {
  callToken,
  pluginCall,
  pluginCopy,
  pluginFollow,
  pluginHistoryReturns,
  pluginLink,
  pluginSees,
} from "../../api/plugins";
import { PLUGIN_API_NEXT } from "../../featureFlags";
import { declaresPage, openPage } from "../folders";
import { argued } from "../kept/argued";
import { ungranted } from "../kept/bridge";
import { type Hand, handless } from "../kept/gesture";
import { ledTo } from "../kept/leading";
import type { Method, Methods } from "../kept/method";
import { openPlugins } from "../kept/opened";
import { LONGEST_TEXT, painted, saidBy } from "../kept/painting";
import { pictured } from "../kept/picture";
import { BridgeRefusal, refusalOf, refused } from "../kept/refusal";
import { type Found, THINGS, type Thing } from "../kept/things";

export const OPEN_METHOD = "ui.open";
export const LINK_METHOD = "docs.openLink";
export const COPY_METHOD = "ui.copy";
export const LEAVE_METHOD = "ui.leave";
const VIEWS = "ui.views";
const RESTORE = "history.restore";
const MOVE = "docs.moveEntry" satisfies keyof TistyMethods;
const LONGEST_ID = 200;

type Finder = (asked: Thing) => Found | undefined;

let finder: Finder | null = null;

export function setOpener(next: Finder | null) {
  finder = next;
}

// Never one that holds a key, who may write or what a plugin is let do.
const LATER_SECTIONS = ["window", "notices", "writing", "storage"] as const;
export type Section = SettingsSection | (typeof LATER_SECTIONS)[number];

type SectionOpener = (section: Section) => void;

let sectionOpener: SectionOpener | null = null;

export function setSectionOpener(next: SectionOpener | null) {
  sectionOpener = next;
}

type ViewOpener = (plugin: string, view: string, beside: boolean) => void;

let viewOpener: ViewOpener | null = null;

export function setViewOpener(next: ViewOpener | null) {
  viewOpener = next;
}

const SECTIONS: readonly Section[] = ["agents", ...(PLUGIN_API_NEXT ? LATER_SECTIONS : [])];

// A file leaves Tisty for an app of the computer, and earlier versions cover what is in front: only right after a press.
const PRESSED: readonly string[] = ["file", "history"] satisfies Thing["kind"][];

const isId = (said: unknown): said is string =>
  typeof said === "string" && said.length > 0 && said.length <= LONGEST_ID;

type Asked =
  | Thing
  | { readonly kind: "settings"; readonly section?: Section }
  | { readonly kind: "page"; readonly id?: string }
  | { readonly kind: "view"; readonly id: string; readonly beside: boolean };

const viewAsked = (args: object): Asked | undefined => {
  const { kind, id, beside = false, ...rest } = args as Record<string, unknown>;
  const fits = kind === "view" && isId(id) && typeof beside === "boolean";
  return fits && Object.keys(rest).length === 0 ? { kind, id, beside } : undefined;
};

export function askedOf(args: unknown): Asked | undefined {
  if (typeof args !== "object" || args === null || Array.isArray(args)) return undefined;
  if (PLUGIN_API_NEXT && "kind" in args && args.kind === "view") return viewAsked(args);
  const { kind: said, id, inFolder, section: at, ...rest } = args as Record<string, unknown>;
  if (Object.keys(rest).length > 0) return undefined;
  if (said === "settings") {
    if (id !== undefined || inFolder !== undefined) return undefined;
    if (at === undefined) return { kind: said };
    const section = SECTIONS.find((one) => one === at);
    return section && { kind: said, section };
  }
  if (at !== undefined) return undefined;
  if (said === "page") {
    if (inFolder !== undefined) return undefined;
    if (id === undefined) return { kind: said };
    return isId(id) ? { kind: said, id } : undefined;
  }
  const kind = THINGS.find((one) => one === said);
  if (!kind || !isId(id)) return undefined;
  if (inFolder === undefined) return { kind, id };
  return kind === "file" && typeof inFolder === "boolean" ? { kind, id, inFolder } : undefined;
}

const CONTENTS = ["text", "png"] as const;

const contentOf = (args: unknown): UiCopyArgs | undefined => {
  if (typeof args !== "object" || args === null) return undefined;
  const [[key, said] = [], ...rest] = Object.entries(args);
  const kind = CONTENTS.find((one) => one === key);
  if (!kind || rest.length > 0 || typeof said !== "string" || !said) return undefined;
  if (said.length > LONGEST_TEXT) throw new BridgeRefusal("too-big");
  return kind === "text" ? { text: said } : { png: said };
};

export function copyAskedOf(args: unknown): UiCopyArgs | undefined {
  const content = contentOf(args);
  if (content) return content;
  if (typeof args !== "object" || args === null) return undefined;
  const { task, doc, ...rest } = args as Record<string, unknown>;
  if (Object.keys(rest).length > 0 || (task === undefined) === (doc === undefined))
    return undefined;
  if (isId(task)) return { task };
  return isId(doc) ? { doc } : undefined;
}

const sees = (plugin: string, at: "doc" | "folder" | "list", id: string): Promise<boolean> =>
  pluginSees(at, id).then(
    ({ by }) => plugin in by,
    () => false,
  );

// Its words are not there yet, were lost or could not be read, and none of it says whether the plugin reaches it.
const WORDLESS: ReadonlySet<string> = new Set(["missing", "behind", "failed"]);

// Rust judges the reach. A document within it may have no words to hand over, and still opens and has a link.
const reached = (plugin: string, [method, id]: Found["read"]): Promise<boolean> =>
  pluginCall(plugin, method, { id }).then(
    () => true,
    (error: unknown) => {
      const { code } = refusalOf(error);
      if (code === "too-big") return true;
      return WORDLESS.has(code) && method === "docs.get" && sees(plugin, "doc", id);
    },
  );

const BUSY_TRIES = 30;
const BUSY_WAIT_MS = 200;

// What it reads is given back, or nothing when it may not read it.
async function surelyRead(plugin: string, method: string, args: object): Promise<unknown> {
  for (let left = BUSY_TRIES; left > 0; left -= 1) {
    const read = await pluginCall(plugin, method, args).then(
      (said) => ({ said, busy: false }),
      (error: unknown) => ({ said: undefined, busy: refusalOf(error).code === "busy" }),
    );
    if (!read.busy) return read.said;
    await new Promise((done) => setTimeout(done, BUSY_WAIT_MS));
  }
  throw new BridgeRefusal("busy");
}

const surelyReadable = async (plugin: string, [method, id]: Found["read"]): Promise<boolean> =>
  (await surelyRead(plugin, method, { id })) !== undefined;

type FolderUnder = TistyMethods["docs.listFolders"]["value"]["items"][number];

// The plugin's own list of folders, so it is told nothing of one that it could not ask for itself.
async function folderUnder(plugin: string, id: string): Promise<FolderUnder | undefined> {
  const all = await surelyRead(plugin, "docs.listFolders", {}).catch(() => undefined);
  const { items = [] } = (all ?? {}) as Partial<TistyMethods["docs.listFolders"]["value"]>;
  return items.find((one) => one.id === id);
}

export async function withinReach(plugin: string, asked: CommandRunArgs): Promise<CommandRunArgs> {
  const { command, doc, task, folder, list, view, choice, agent } = asked;
  const [seenDoc, seenTask, seenFolder, seenList] = await Promise.all([
    doc !== undefined && surelyRead(plugin, "docs.get", { id: doc }),
    task !== undefined && surelyReadable(plugin, ["tasks.get", task]),
    folder !== undefined && sees(plugin, "folder", folder),
    list !== undefined && sees(plugin, "list", list),
  ]);
  const holding = (seenDoc || {}) as Partial<TistyMethods["docs.get"]["value"]>;
  const over = seenFolder ? folder : holding.folder;
  const next = PLUGIN_API_NEXT && speaksNext(plugin);
  const under = next && over ? await folderUnder(plugin, over) : undefined;
  return {
    command,
    ...(under && { under }),
    ...(seenDoc ? { doc } : {}),
    ...(seenTask && { task }),
    ...(seenFolder && { folder }),
    ...(seenList && { list }),
    ...(view !== undefined && { view }),
    ...(choice !== undefined && { choice }),
    ...(agent !== undefined && { agent }),
  };
}

const nameOf = ([method, id]: Found["read"]): string => `${method} ${id}`;

// Where an entry went is named by Tisty in its answer, so a page may take the person there though it cannot read it.
export function wentBy(methods: Record<string, Method>): ReadonlySet<string> {
  const went = new Set<string>();
  const move = methods[MOVE];
  methods[MOVE] = {
    ...move,
    run: async (args, ...rest) => {
      const said = (await move.run(args, ...rest)) as TistyMethods[typeof MOVE]["value"];
      const { kind } = args as TistyMethods[typeof MOVE]["args"];
      went.add(nameOf([kind === "task" ? "tasks.get" : "docs.get", said.id]));
      return said;
    },
  };
  return went;
}

const speaksNext = (plugin: string): boolean =>
  openPlugins().find((one) => one.id === plugin)?.speaksNext ?? false;

const holds = (plugin: string, permission: string): boolean =>
  openPlugins()
    .find((one) => one.id === plugin)
    ?.granted.includes(permission) ?? false;

const lacking = (plugin: string, permission: string): BridgeRefusal => {
  const off = openPlugins().find((one) => one.id === plugin)?.off;
  return new BridgeRefusal("denied", { data: { lacks: ungranted(permission, off) } });
};

// Tisty shows the versions and the person decides, so a plugin that may ask to go back opens them of what it cannot read.
const returns = async (plugin: string, { kind, id }: Thing): Promise<boolean> =>
  PLUGIN_API_NEXT &&
  kind === "history" &&
  holds(plugin, RESTORE) &&
  pluginHistoryReturns(plugin, id).catch(() => false);

async function showsView(
  plugin: string,
  { id, beside }: Extract<Asked, { kind: "view" }>,
  allowed: () => boolean,
  hand: Hand,
) {
  const owner = openPlugins().find((one) => one.id === plugin);
  if (!owner?.speaksNext || !owner.contributes?.views?.some((one) => one.id === id))
    throw new BridgeRefusal("invalid");
  if (!owner.granted.includes(VIEWS)) throw lacking(plugin, VIEWS);
  if (allowed() && (await hand.claim())?.() && allowed()) viewOpener?.(plugin, id, beside);
}

// The answer is the same whether or not the id exists, so opening tells a plugin nothing it could not read.
export function opens(
  plugin: string,
  allowed: () => boolean,
  hand: Hand,
  went?: ReadonlySet<string>,
): Methods {
  return {
    [OPEN_METHOD]: {
      permission: OPEN_METHOD,
      ...(PLUGIN_API_NEXT && { beside: [RESTORE] }),
      run: async (args) => {
        const asked = askedOf(args);
        if (!asked) throw new BridgeRefusal("invalid");
        const onlyReturns =
          PLUGIN_API_NEXT && holds(plugin, RESTORE) && !holds(plugin, OPEN_METHOD);
        if (onlyReturns && asked.kind !== "history") throw lacking(plugin, OPEN_METHOD);
        if (asked.kind === "settings") {
          if (asked.section !== undefined && asked.section !== "agents" && !speaksNext(plugin))
            throw new BridgeRefusal("invalid");
          const pressed = allowed() && (await hand.claim())?.() && allowed();
          if (pressed && asked.section) sectionOpener?.(asked.section);
          else if (pressed) await pluginConfigure(plugin).catch(() => undefined);
          return null;
        }
        if (asked.kind === "page") {
          if (!declaresPage(plugin, asked.id)) throw new BridgeRefusal("invalid");
          if (allowed()) openPage(plugin, asked.id);
          return null;
        }
        if (asked.kind === "view") {
          await showsView(plugin, asked, allowed, hand);
          return null;
        }
        // Read or not, the press is spent.
        const pressed = !PRESSED.includes(asked.kind) || (await hand.claim())?.();
        const found = pressed && allowed() ? finder?.(asked) : undefined;
        const reads =
          found &&
          !onlyReturns &&
          (went?.has(nameOf(found.read)) || (await reached(plugin, found.read)));
        if (found && (reads || (await returns(plugin, asked))) && allowed()) found.open();
        return null;
      },
    },
    ...follows(plugin, allowed, hand),
  };
}

// A page gives a call up long before a person reads an address, so past this it hears what it would hear for a no.
const ANSWERS_WITHIN_MS = 5_000;

async function followed(plugin: string, args: unknown): Promise<null> {
  let late: ReturnType<typeof setTimeout> | undefined;
  const asked = new Promise<null>((done) => {
    late = setTimeout(() => done(null), ANSWERS_WITHIN_MS);
  });
  const opened = pluginFollow(plugin, args, callToken()).then(() => null, refused);
  return Promise.race([opened, asked]).finally(() => clearTimeout(late));
}

// The plugin names a link of a document it reads and never where it leads: Rust reads that, once the person pressed.
function follows(plugin: string, allowed: () => boolean, hand: Hand): Methods {
  return {
    [LINK_METHOD]: {
      permission: "docs.read",
      beside: ["docs.private"],
      run: async (args) => {
        if (!(await hand.claim())?.() || !allowed()) throw handless();
        const aimed = await pluginLink(plugin, args).catch(refused);
        if ("widget" in aimed) {
          if (!allowed()) throw new BridgeRefusal("stopped");
          await viewPiece("widget", undefined, undefined, aimed.widget, false).catch(() => {
            throw new BridgeRefusal("failed");
          });
          return null;
        }
        const led = ledTo(aimed.to);
        if (!led) throw new BridgeRefusal("missing");
        if (!allowed()) throw new BridgeRefusal("stopped");
        if (led.kind === "web") return followed(plugin, args);
        finder?.(led)?.open();
        return null;
      },
    },
  };
}

/** Opens what a plugin named by itself, and only when it already reaches it: whether it did is told to nobody. */
export async function openWithin(plugin: string, asked: Thing, allowed: () => boolean) {
  const found = finder?.(asked);
  if (found && (await reached(plugin, found.read)) && allowed()) found.open();
}

const copiesContent = async (plugin: string, content: { text: string } | { png: string }) => {
  if ("text" in content) return pluginCopy(plugin, content);
  const svg = pictured({ svg: content.png }, Number.POSITIVE_INFINITY);
  if (!svg) throw new BridgeRefusal("invalid");
  return pluginCopy(plugin, { png: Array.from(await painted(svg, "image/png")) });
};

const linked = ({ task, doc }: UiCopyArgs): Thing[] => [
  ...(task === undefined ? [] : [{ kind: "task", id: task } as const]),
  ...(doc === undefined ? [] : [{ kind: "doc", id: doc } as const]),
];

// A link only of what is within the plugin's reach, and anything only right after the person pressed something in its frame.
export function copies(plugin: string, allowed: () => boolean, hand: Hand): Methods {
  return {
    [COPY_METHOD]: {
      permission: COPY_METHOD,
      run: async (args) => {
        const asked = copyAskedOf(args);
        if (!asked) throw new BridgeRefusal("invalid");
        // Spent whether or not it could be read, which the plugin would learn otherwise.
        const pressed = (await hand.claim())?.() && allowed();
        if (asked.text !== undefined || asked.png !== undefined) {
          if (!pressed) throw handless();
          await copiesContent(plugin, asked).catch((error: unknown) => {
            throw error instanceof BridgeRefusal ? error : saidBy(error);
          });
          return null;
        }
        const [thing] = linked(asked);
        const found = pressed && thing ? finder?.(thing) : undefined;
        if (found?.address && (await reached(plugin, found.read)) && allowed())
          await copied(await found.address());
        return null;
      },
    },
  };
}

// The view asks to go back where the person came from, as Escape does in the window's own views.
export function leaves(leave: (() => void) | undefined, allowed: () => boolean): Methods {
  return {
    [LEAVE_METHOD]: {
      permission: VIEWS,
      run: async (args) => {
        argued(args, []);
        if (allowed()) leave?.();
        return null;
      },
    },
  };
}
