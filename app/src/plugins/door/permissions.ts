import type { Lacks } from "tisty-api";
import { pluginConfigure } from "../../api/pluginKeeping";
import {
  type FolderKept,
  openFilesSettings,
  pluginAssistants,
  pluginFoldersKept,
  pluginKnock,
  pluginLacksOne,
  pluginSaidNo,
  pluginStanding,
  type WhichPermission,
} from "../../api/plugins";
import {
  type AskedBy,
  askPerson,
  isAsked,
  oneAtATime,
  type PermissionAsked,
} from "../asking/asking";
import { argued } from "../kept/argued";
import { ungranted, type Wiring } from "../kept/bridge";
import { handless } from "../kept/gesture";
import { answeredLacking, dropsLacking, follows, lookAgain, silenced } from "../kept/lacking";
import type { Methods, Waiting } from "../kept/method";
import { openPlugins } from "../kept/opened";
import { BridgeRefusal, refusalOf } from "../kept/refusal";

export const CHECK_METHOD = "permissions.check";
export const REQUEST_METHOD = "permissions.ask";
export const MOST_NOES = 5;
const LONGEST = 1_000;

type Asked = { method: string; path?: string; reach?: unknown };
type Standing = { readonly lacks: Lacks | null; readonly which?: WhichPermission };
type Wired = Pick<Wiring, "methods" | "grants" | "off" | "hand" | "onPermission">;

const asked = new Map<string, Set<string>>();

// A yes is no nuisance, so only what the person refused counts towards asking them no more.
const noes = new Map<string, number>();

export const forgetRequests = () => {
  asked.clear();
  noes.clear();
};

function read(args: unknown, next: boolean): Asked {
  const known = next ? ["method", "path", "reach"] : ["method", "path"];
  const { method, path, reach } = argued(args, known);
  const short = (one: unknown): one is string => typeof one === "string" && one.length <= LONGEST;
  if (!short(method) || (path !== undefined && !short(path))) throw new BridgeRefusal("invalid");
  return {
    method,
    ...(path === undefined ? {} : { path }),
    ...(reach === undefined ? {} : { reach }),
  };
}

// The rest of what lacks is looked at only once that very permission is given.
async function lacksOne(
  plugin: string,
  { methods }: Wired,
  { method, reach }: Asked,
): Promise<Standing | null> {
  const known = Object.prototype.hasOwnProperty.call(methods, method) ? methods[method] : undefined;
  const now = await pluginLacksOne(
    plugin,
    method,
    known?.free ? undefined : known?.permission,
    reach,
  ).catch((error: unknown) => {
    throw refusalOf(error);
  });
  return now && { lacks: now.lacks, which: now.which ?? undefined };
}

async function standing(plugin: string, wired: Wired, asked: Asked): Promise<Standing> {
  const { methods, grants, off } = wired;
  const { method, path } = asked;
  const inWindow = (): Lacks | null => {
    if (!Object.prototype.hasOwnProperty.call(methods, method)) throw new BridgeRefusal("unknown");
    const { permission, free } = methods[method];
    return free || grants.has(permission) ? null : ungranted(permission, off);
  };
  if (method === CHECK_METHOD || method === REQUEST_METHOD) return { lacks: null };
  const one = asked.reach === undefined ? null : await lacksOne(plugin, wired, asked);
  if (one) return one;
  const now = await pluginStanding(plugin, method, path).catch((error: unknown) => {
    const why = refusalOf(error);
    if (why.code === "unknown") return inWindow();
    throw why;
  });
  follows(plugin, method, path, now);
  return { lacks: now };
}

async function told(plugin: string, lacks: Lacks | null, next: boolean) {
  if (!next) return { lacks };
  const assistants = await pluginAssistants(plugin).catch((error: unknown) => {
    throw refusalOf(error);
  });
  return { lacks, assistants };
}

function act(plugin: string, lacks: Lacks, { path, which }: How): Promise<void> {
  if (lacks.by === "person") return pluginConfigure(plugin, which?.key ?? lacks.permission);
  return lacks.ask === "now" ? pluginKnock(plugin, path) : openFilesSettings();
}

interface How {
  readonly method?: string;
  readonly path?: string;
  readonly which?: WhichPermission;
  readonly signal?: AbortSignal;
  readonly waiting?: Waiting;
  readonly allowed?: () => boolean;
}

export async function requests(
  plugin: string,
  lacks: Lacks,
  { method, path, which, signal, waiting = (question) => question, allowed }: How = {},
): Promise<"yes" | "no" | undefined> {
  if (lacks.by === "nowhere" || lacks.ask === "never" || silenced(lacks)) return undefined;
  const folders: readonly FolderKept[] =
    lacks.by === "system"
      ? (await pluginFoldersKept(plugin, { method, path })).filter((one) => one.ask === lacks.ask)
      : [];
  if (lacks.by === "system" && folders.length === 0) {
    dropsLacking(plugin, lacks);
    await lookAgain();
    return undefined;
  }
  const key = JSON.stringify([
    lacks.by,
    which?.key ?? lacks.permission,
    // A no changes how one of the person's can be asked for, and it is still the same one.
    lacks.by === "person" ? null : lacks.ask,
    ...folders.map((one) => one.folder),
  ]);
  const all = asked.get(plugin) ?? new Set<string>();
  if (allowed && (all.has(key) || (noes.get(plugin) ?? 0) >= MOST_NOES)) return undefined;
  if (allowed && !allowed()) throw handless();
  const from = openPlugins().find((one) => one.id === plugin);
  const wanted: AskedBy & PermissionAsked = {
    kind: "permission",
    plugin: from?.name ?? plugin,
    from: from ?? { id: plugin },
    lacks,
    folders: folders.map((one) => one.folder),
    which,
  };
  const question = askPerson(wanted, () => act(plugin, lacks, { path, which }), signal);
  const shown = isAsked(wanted);
  if (shown) {
    asked.set(plugin, all.add(key));
    answeredLacking(plugin, lacks);
  }
  const yes = await waiting(question);
  void lookAgain();
  if (yes) return "yes";
  // One shut without an answer counts too, or closing the page each time would let it ask forever.
  if (shown) noes.set(plugin, (noes.get(plugin) ?? 0) + 1);
  if (signal?.aborted) return undefined;
  if (lacks.by === "person" && lacks.ask === "now")
    await pluginSaidNo(plugin, which?.key ?? lacks.permission).catch(() => undefined);
  return "no";
}

export function asksPermissions(plugin: string, wired: Wired, next = false): Methods {
  return {
    [CHECK_METHOD]: {
      permission: CHECK_METHOD,
      free: true,
      run: async (args) =>
        told(plugin, (await standing(plugin, wired, read(args, next))).lacks, next),
    },
    [REQUEST_METHOD]: {
      permission: REQUEST_METHOD,
      free: true,
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin, async () => {
          const wanted = read(args, next);
          const claimed = wired.hand?.claimToAsk();
          const { lacks, which } = await standing(plugin, wired, wanted);
          if (!lacks || lacks.ask === "never" || silenced(lacks)) return told(plugin, lacks, next);
          const claim = await claimed;
          if (!claim) throw handless();
          const said = await requests(plugin, lacks, {
            method: wanted.method,
            path: wanted.path,
            which,
            signal,
            waiting,
            allowed: claim,
          });
          if (said === "yes") {
            wired.hand?.agreed();
            if (lacks.by === "person") wired.onPermission?.(lacks.permission);
          }
          if (said === "no") wired.hand?.refused();
          return told(plugin, (await standing(plugin, wired, wanted)).lacks, next);
        }),
    },
  };
}
