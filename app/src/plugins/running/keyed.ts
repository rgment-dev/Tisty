import type { PageKind } from "tisty-api";
import { goingNow, onGoing } from "../../dropLater";
import { focused, focusWays } from "../../focusing";
import { modKey } from "../../ui/macKeys";

export const KEYS_SAID = "tisty-keys";
export const ACTED = "acted";
export const GLANCE = "glance";
export const MENU = "menu";
export const STEPPED = "stepped";
export const MOVED = "moved";
export const PRESSED = "pressed";
export const TURNED = "turned";
export const OVER = "over";
export const AWAY = "away";
export const ESCAPED = "escape";
export const UNTAKEN = "untaken";
const POINTED = "tisty:frame-pointed";
const ESCAPES = "tisty:frame-escapes";
const SEALED_ORIGIN = "null";

interface Shortcut {
  readonly name: string;
  readonly key: string;
  /** Another that asks for the same, as the one a layout writes with Shift. */
  readonly alike?: string;
  readonly code: string;
  readonly shift: boolean | null;
  readonly command: boolean;
  readonly keeps: "nowhere" | "rich" | "fields";
  readonly only?: PageKind;
}

const letter = (name: string, key: string, more: Partial<Shortcut> = {}): Shortcut => ({
  name,
  key,
  code: `Key${key.toUpperCase()}`,
  shift: false,
  command: true,
  keeps: "nowhere",
  ...more,
});

export const SHORTCUTS: readonly Shortcut[] = [
  letter("palette", "p"),
  letter("actions", "p", { shift: true }),
  letter("find", "k", { keeps: "rich" }),
  letter("newDoc", "n"),
  letter("fold", "b", { keeps: "fields" }),
  letter("shortcuts", "/", { code: "Slash", shift: null, keeps: "fields" }),
  letter("help", "F1", { code: "F1", shift: null, command: false }),
  letter("bigger", "+", { alike: "=", code: "NumpadAdd", shift: null }),
  letter("smaller", "-", { alike: "_", code: "NumpadSubtract", shift: null }),
  letter("even", "0", { code: "Numpad0", shift: null }),
  letter("seek", "f", { only: "block" }),
  letter("reader", "r", { shift: true, only: "sheet" }),
  letter("focus", "f", { shift: true, only: "sheet" }),
  letter("full", "F11", { code: "F11", shift: null, command: false, only: "sheet" }),
];

// An editor of a block undoes its own words.
const BLOCKS: ReadonlySet<PageKind> = new Set(["block", "block-window"]);

// Taken from a page only while a delete waits: the rest of the time what it undoes is its own.
const UNDO = letter("undo", "z", { keeps: "fields" });

const ctrlCommands = modKey({ ctrlKey: true, metaKey: false });

const asked = ({ name }: Shortcut) => name !== "full" || focusWays().full;

const heardIn = (kind: PageKind, whole: boolean) =>
  [...SHORTCUTS, ...(goingNow() && !BLOCKS.has(kind) ? [UNDO] : [])].filter(
    (one) => (one.only ? one.only === kind : whole) && asked(one),
  );

export const told = (kind: PageKind = "view", whole = true) =>
  heardIn(kind, whole).map(({ name, key, alike, code, shift, command, keeps }) => ({
    name,
    lower: key.length === 1 ? key.toLowerCase() : key,
    upper: alike ?? key.toUpperCase(),
    code,
    printed: code.startsWith("Key"),
    shift,
    command: command ? (ctrlCommands ? "ctrl" : "meta") : "none",
    keeps,
  }));

const pressed = ({ key, code, shift, command }: Shortcut) =>
  new KeyboardEvent("keydown", {
    key: shift && key.length === 1 ? key.toUpperCase() : key,
    code,
    shiftKey: shift === true,
    ctrlKey: command && ctrlCommands,
    metaKey: command && !ctrlCommands,
    bubbles: true,
    cancelable: true,
  });

const ESCAPE = letter("leave", "Escape", { code: "Escape", command: false });

const share = (said: unknown) => (typeof said === "number" && said > 0 ? Math.min(said, 1) : 0);

// The page meets it on the frame as on a drawing of Tisty's own, so it opens the menu it always opens there.
const asksMenu = (frame: HTMLIFrameElement, across: unknown, down: unknown) => {
  const box = frame.getBoundingClientRect();
  const pressed = {
    bubbles: true,
    cancelable: true,
    button: 2,
    clientX: box.left + share(across) * box.width,
    clientY: box.top + share(down) * box.height,
  };
  for (const name of ["mousedown", "mouseup"]) frame.dispatchEvent(new MouseEvent(name, pressed));
  frame.dispatchEvent(new MouseEvent("contextmenu", pressed));
};

/** Tells a block's page whether the mouse rests on it, which the page cannot know until it moves. */
export const pointsAt = (frame: HTMLIFrameElement, over: boolean) =>
  frame.dispatchEvent(new CustomEvent(POINTED, { detail: over }));

/** Hands an Escape pressed outside a view to its page, which lets go of what it holds before it is left. False with no page to take it. */
export const escapesIn = (frame: HTMLIFrameElement): boolean =>
  !frame.dispatchEvent(new CustomEvent(ESCAPES, { cancelable: true }));

let answering = false;

export const answersKeys = (yes: boolean) => {
  answering = yes;
};

export interface Heard {
  /** A press of the person's, and whether it only walks to the next button. */
  onActed?(walking?: boolean): void;
  /** They scrolled something in the frame. */
  onMoved?(): void;
  /** They pressed inside the frame, with no word yet on what the press did. */
  onPressed?(): void;
  /** The pointer rests on a link to a document, by its ticket and its place, or left it. */
  onGlance?(said: readonly unknown[]): void;
  /** The keys came to the frame, or left it. */
  onTurned?(): void;
  /** They walked to the next button of a player inside the frame, which is no press for its plugin. */
  onWalked?(): void;
  /** Whether a page of Tisty's that plays a file may be inside the frame. */
  plays?(): boolean;
}

// A cross-origin window tells its parent and nothing else.
const inside = (source: MessageEventSource | null, frame: HTMLIFrameElement): boolean =>
  source !== null && "parent" in source && source.parent === frame.contentWindow;

// A page may draw its players again and again, and one that is gone says nothing of it.
const PLAYERS_AT_MOST = 32;

interface Player {
  readonly from: MessageEventSource;
  readonly port: MessagePort;
  readonly ends: () => void;
}

const isGone = (from: MessageEventSource) => "closed" in from && from.closed;

export function hearsKeys(
  frame: HTMLIFrameElement,
  kind: PageKind = "view",
  { onActed, onGlance, onMoved, onPressed, onTurned, onWalked, plays }: Heard = {},
): () => void {
  const page = frame.ownerDocument;
  const window = page.defaultView;
  let port: MessagePort | undefined;
  let players: Player[] = [];
  let unheard = () => {};
  const leaves = (one: Player) => {
    one.ends();
    one.port.close();
  };
  const joins = (one: Player) => {
    const kept = players.filter(({ from }) => from !== one.from && !isGone(from));
    const next = [...kept, one].slice(-PLAYERS_AT_MOST);
    for (const had of players) if (!next.includes(had)) leaves(had);
    players = next;
  };
  const press = (whole: boolean, name: unknown) => {
    const one = heardIn(kind, whole).find((shortcut) => shortcut.name === name);
    if (one && page.activeElement === frame && page.hasFocus())
      document.body.dispatchEvent(pressed(one));
  };
  // The page took it for nothing of its own, so with focus mode on it leaves the mode, as over a page of Tisty's.
  const untaken = () => {
    if (kind === "sheet" && focused() && page.activeElement === frame)
      document.body.dispatchEvent(pressed(ESCAPE));
  };
  const tellsKeys = (to: MessagePort, whole: boolean): (() => void) => {
    const tells = () => to.postMessage(told(kind, whole));
    if (heardIn(kind, whole).length) tells();
    return whole && !BLOCKS.has(kind) ? onGoing(tells) : () => {};
  };
  // What is done in a player is done to it, and is no press of the person's for the plugin to use.
  const metPlayer = (event: MessageEvent) => {
    if (event.origin !== SEALED_ORIGIN || event.data !== KEYS_SAID || !event.ports[0]) return;
    const from = event.source;
    if (!from || !inside(from, frame) || !plays?.()) return;
    const its = event.ports[0];
    const whole = answering;
    its.onmessage = ({ data }) => {
      if (data === PRESSED) return onPressed?.();
      if (data === TURNED) return onTurned?.();
      if (data === STEPPED) return onWalked?.();
      press(whole, data);
    };
    joins({ from, port: its, ends: tellsKeys(its, whole) });
  };
  const met = (event: MessageEvent) => {
    if (!event.source || event.source !== frame.contentWindow) return;
    window?.removeEventListener("message", met);
    if (event.origin !== SEALED_ORIGIN) return;
    if (event.data !== KEYS_SAID || !event.ports[0]) return;
    port = event.ports[0];
    const whole = answering;
    const menus = kind === "block";
    port.onmessage = ({ data }) => {
      if (data === ACTED || data === STEPPED) return onActed?.(data === STEPPED);
      if (data === MOVED) return onMoved?.();
      if (data === PRESSED) return onPressed?.();
      if (data === TURNED) return onTurned?.();
      if (data === UNTAKEN) return untaken();
      if (Array.isArray(data) && data[0] === GLANCE) return onGlance?.(data.slice(1));
      if (Array.isArray(data) && data[0] === MENU)
        return menus ? asksMenu(frame, data[1], data[2]) : undefined;
      press(whole, data);
    };
    if (menus) port.postMessage(MENU);
    unheard = tellsKeys(port, whole);
  };
  const points = (event: Event) =>
    port?.postMessage((event as CustomEvent<boolean>).detail ? OVER : AWAY);
  const escapes = (event: Event) => {
    if (!port) return;
    port.postMessage(ESCAPED);
    event.preventDefault();
  };
  window?.addEventListener("message", met);
  if (plays) window?.addEventListener("message", metPlayer);
  frame.addEventListener(ESCAPES, escapes);
  if (kind === "block") frame.addEventListener(POINTED, points);
  return () => {
    frame.removeEventListener(POINTED, points);
    frame.removeEventListener(ESCAPES, escapes);
    window?.removeEventListener("message", met);
    window?.removeEventListener("message", metPlayer);
    unheard();
    port?.close();
    for (const one of players) leaves(one);
  };
}
