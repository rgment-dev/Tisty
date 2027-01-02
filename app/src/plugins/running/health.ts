import { onTold } from "../../api/events";
import { pluginAnswered, pluginFailed, pluginsOpen, pluginWorked } from "../../api/plugins";
import type { Bridge, Fault as Broke } from "../kept/bridge";
import { openPlugins, setOpen } from "../kept/opened";
import { closesPlayers } from "../kept/players";
import { seeAgentsWork } from "../kept/seeingAgentsWork";
import { openedWith } from "./carrying";
import { movesOut, parts, partsOnSilence } from "./homes";
import { askWent, tellWent } from "./went";

// The watch asks each frame that talks to Tisty whether it is still there; any answer will do.
export const PING_METHOD = "ping";
// Well past a heavy layout on the frame's own thread, such as the brain viewer's first drawing.
export const PING_EVERY_MS = 20_000;
export const PING_WITHIN_MS = 10_000;
// Asked only once a process has ended, so a page that is merely busy has this long to show it is alive.
export const FELL_WITHIN_MS = 2_000;

// Broken on the bridge, with the process of its page ended, or silent to a ping, which says nothing of its work.
type Fault = Broke | "fallen" | "missed";

interface Page {
  readonly address: string;
  /** Whether it runs in the process Tisty's own share. */
  readonly shared: boolean;
  /** Whether it is inside the page of another frame, which the engine may not name when its process ends. */
  readonly nested?: boolean;
  readonly bridge?: Bridge;
}

interface Held {
  readonly id: string;
  readonly page: Page;
}

const frames = new Map<string, Map<() => void, Page | undefined>>();
// Told as ended, or being asked: each window hears what every other one is told, and a page ends once.
const doubted = new WeakSet<Page>();

// Each frame of a plugin, so a stop reaches all of them at once.
export function held(id: string, stop: () => void, page?: Page): () => void {
  const all = frames.get(id) ?? new Map();
  all.set(stop, page);
  frames.set(id, all);
  return () => {
    all.delete(stop);
    if (all.size > 0 || frames.get(id) !== all) return;
    frames.delete(id);
    closesPlayers(id);
  };
}

export function stopAll(id: string): void {
  for (const stop of [...(frames.get(id)?.keys() ?? [])]) stop();
  movesOut(id);
}

// A plugin that must not run any more: its frames stop and the window lets go of what it brought.
export function letGo(id: string): void {
  stopAll(id);
  setOpen(openPlugins().filter((one) => one.id !== id));
}

// What the person just changed holds at once, without a restart: the open list is asked for anew,
// and a plugin no longer in it stops wherever it still has a frame.
export async function reopened(): Promise<void> {
  const [open, went] = await Promise.all([openedWith(pluginsOpen), askWent()]);
  // One with no frame here may have hung in another window, so it moves out too.
  const were = new Set([...frames.keys(), ...openPlugins().map((one) => one.id)]);
  for (const id of were) if (!open.some((one) => one.id === id)) stopAll(id);
  tellWent(went);
  void seeAgentsWork();
  setOpen(open);
}

// A failure is told to Rust and never dropped; what Rust answers decides what the window does with the plugin.
// Says whether it counted.
export function failed(id: string, fault: Fault): Promise<boolean> {
  if ((fault === "silent" || fault === "missed") && partsOnSilence(id))
    return Promise.resolve(false);
  return pluginFailed(id, fault).then(
    async (said) => {
      if (said === "stopped") {
        letGo(id);
      } else if (said === "restored") {
        stopAll(id);
        await reopened();
      }
      return true;
    },
    () => false,
  );
}

// With its process ended a page answers nothing more, and the engine paints a dead frame of its own in its place.
export async function fell(addresses: readonly string[]): Promise<void> {
  // What ends in another window is heard here too, so only the pages of this one count.
  const here = [...frames].map(([id, all]) =>
    [...all.values()].flatMap((page) => (page && !doubted.has(page) ? [{ id, page }] : [])),
  );
  const named = here.flat().filter(({ page }) => addresses.includes(page.address));
  for (const { page } of named) doubted.add(page);
  // A page may write any path as its own, though never another origin.
  const origins = new Set(addresses.map(originOf));
  const unsure = ({ page }: Held) =>
    origins.size ? origins.has(originOf(page.address)) : page.nested;
  // With nobody named it may be a page that only closed, and no busy one is to lose its work for that.
  const withinMs = origins.size ? FELL_WITHIN_MS : PING_WITHIN_MS;
  await Promise.all([
    ended(named),
    ...here.map(async (pages) => {
      const asked = pages.filter((one) => !named.includes(one) && unsure(one));
      const quiet = await Promise.all(asked.map(({ page }) => silent(page, withinMs)));
      await ended(asked.filter((_, at) => quiet[at]));
    }),
  ]);
}

const originOf = (address: string): string => address.split("/", 3).join("/");

async function ended(pages: readonly Held[]): Promise<void> {
  // What fell with the others says nothing of whose fault it was.
  if (pages.some(({ page }) => page.shared)) parts();
  const alone = new Set(pages.filter(({ page }) => !page.shared).map(({ id }) => id));
  await Promise.all([...alone].map((id) => failed(id, "fallen")));
}

async function silent(page: Page, withinMs: number): Promise<boolean> {
  const { bridge } = page;
  if (!bridge?.heard) return false;
  doubted.add(page);
  try {
    await bridge.call(PING_METHOD, null, withinMs);
  } catch (error) {
    if (counted(bridge, error) === "silent") return true;
  }
  doubted.delete(page);
  return false;
}

export function hearsFalls(): () => void {
  const heard = onTold("pluginFell", ({ payload }) => void fell(payload));
  return () => void heard.then((off) => off()).catch(() => undefined);
}

export function worked(id: string): void {
  void pluginWorked(id).catch(() => undefined);
}

// What counts against a plugin from a call of Tisty's: only a frame that talks to Tisty is expected to answer.
export function counted(
  bridge: Pick<Bridge, "stopped" | "heard">,
  error: unknown,
): Broke | undefined {
  return bridge.stopped || !bridge.heard ? undefined : faultOf(error);
}

// Only a reply the plugin sent, even one that says no, shows it is there; a refusal Tisty made before sending shows nothing.
export function answered(error: unknown): boolean {
  return (error as { code?: unknown } | null)?.code === "failed";
}

// What a call of Tisty's to a plugin found: silence and garbage count, any answer at all shows it is there.
export function faultOf(error: unknown): Broke | undefined {
  const code = (error as { code?: unknown } | null)?.code;
  if (code === "timeout") return "silent";
  if (code === "invalid") return "unreadable";
  return undefined;
}

// Only a frame that talks to Tisty is asked; silence or garbage counts, any answer, even a refusal, does not. An answer
// takes back only the pings this frame missed, late as it may come: a page that is there may still fail at its work.
export function watched(
  id: string,
  bridge: Bridge,
  everyMs = PING_EVERY_MS,
  withinMs = PING_WITHIN_MS,
): () => void {
  let missed = 0;
  let counting = Promise.resolve();
  const isThere = async () => {
    await counting;
    if (missed === 0) return;
    void pluginAnswered(id, missed).catch(() => undefined);
    missed = 0;
  };
  const watch = setInterval(() => {
    if (bridge.stopped || !bridge.heard) return;
    bridge.call(PING_METHOD, null, withinMs, isThere).then(isThere, (error: unknown) => {
      if (answered(error)) return void isThere();
      const fault = counted(bridge, error);
      if (fault !== "silent") return fault && void failed(id, fault);
      counting = failed(id, "missed").then((told) => {
        if (told) missed += 1;
      });
    });
  }, everyMs);
  return () => clearInterval(watch);
}
