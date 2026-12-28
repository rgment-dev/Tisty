import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { wordsIn, zoomOf } from "tisty-editor/read";
import { platform } from "tisty-platform";
import { useDeskActsIfAny } from "../desk";
import {
  FOCUS_ASKED,
  type FocusWays,
  filledTo,
  focused,
  focusOffer,
  focusTo,
  focusWays,
  useFocused,
  useFocusWays,
} from "../focusing";
import { fill, locale, perCount } from "../locales";
import { covered, shutSeeker } from "./finding";
import { letterOf, modKey } from "./macKeys";
import { CHOSEN } from "./pageChoosing";
import { composingKey } from "./pageWriter";

export const FOCUS_KEY = platform.keys.shiftedShortcut("F");

const RESTS = 1200;
const STYLE = "tisty-focus";
const OWN_KEYS = "input, textarea, select, [contenteditable], .cm-editor, [role='menu']";
const FIELDS = "input, textarea, select";
const MARKDOWN = ".page.whole";
const HELD = `.${CHOSEN}, .cm-chosen`;
const SUGGESTED = ".cm-tooltip-autocomplete";

export const focusAsked = (event: KeyboardEvent): boolean =>
  modKey(event) && event.shiftKey && !event.altKey && !event.repeat && letterOf(event) === "f";

const fullAsked = (event: KeyboardEvent): boolean => event.key === "F11" && focusWays().full;

// A notice standing takes the first Esc, so the mode leaves only on the next one.
const noticed = new WeakSet<Event>();
const weighNotice = (event: KeyboardEvent) => {
  if (event.key === "Escape" && document.querySelector("[data-notice]")) noticed.add(event);
};

const leaving = (event: KeyboardEvent, own: string): boolean => {
  if (event.key !== "Escape" || event.defaultPrevented || noticed.has(event) || covered())
    return false;
  const target = event.target as { closest?: (sought: string) => Element | null } | null;
  return !target?.closest?.(own);
};

const shutOver = (page: Document): boolean => {
  const menu = page.querySelector<HTMLElement>(".cm-bar-menu:not([hidden])");
  if (menu) menu.hidden = true;
  const calendar = page.querySelector<HTMLElement>('.page-dateline [aria-expanded="true"]');
  calendar?.click();
  return Boolean(menu ?? calendar) || shutSeeker();
};

// The page hands its keys to the window as new ones, so Esc is weighed here, before the page answers it.
const pageKeys = (page: Document) => {
  const keyed = (event: KeyboardEvent) => {
    const block = (event.target as Element | null)?.closest?.(".editing");
    if (block && fullAsked(event)) {
      event.preventDefault();
      if (!covered()) focusTo(!focused());
      return;
    }
    if (event.key !== "Escape" || composingKey(event) || !focused()) return;
    weighNotice(event);
    const free = !page.querySelector(SUGGESTED) && leaving(event, FIELDS);
    const shut = free && shutOver(page);
    // The Markdown view would choose the paragraph with it.
    if (shut || (free && page.querySelector(MARKDOWN))) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (!shut) focusTo(false);
      return;
    }
    // Blocks chosen before are let go with this same key, which the page then takes for itself.
    const held = page.querySelector(HELD) !== null;
    setTimeout(() => {
      if (!focused()) return;
      if (held ? !noticed.has(event) && !covered() : leaving(event, FIELDS)) focusTo(false);
    });
  };
  page.addEventListener("keydown", keyed, true);
  return () => page.removeEventListener("keydown", keyed, true);
};

// Only what the mode filled is given back: a window already full screen stays so when the mode ends.
const fillWindow = (): (() => void) => {
  let gone = false;
  let filled = false;
  const win = getCurrentWindow();
  // Full screen left by hand while the mode stays brings the window's buttons back.
  const resized = () => {
    if (filled)
      void win
        .isFullscreen()
        .then((still) => !gone && filledTo(still))
        .catch(() => {});
  };
  window.addEventListener("resize", resized);
  void (async () => {
    if (await win.isFullscreen()) return;
    await win.setFullscreen(true);
    filled = true;
    if (gone) await win.setFullscreen(false);
    else filledTo(true);
  })().catch(() => {});
  return () => {
    gone = true;
    window.removeEventListener("resize", resized);
    filledTo(false);
    if (filled) void win.setFullscreen(false).catch(() => {});
  };
};

// The shortcut, Esc and the palette switch the mode while a document is open; with none, it ends.
export function useFocusMode(able: boolean): boolean {
  const on = useFocused();
  const { full } = useFocusWays();
  useEffect(() => {
    if (!able) {
      focusTo(false);
      return;
    }
    focusOffer(true);
    const flip = () => focusTo(!focused());
    const keyed = (event: KeyboardEvent) => {
      if (focusAsked(event) || fullAsked(event)) {
        event.preventDefault();
        if (!covered()) flip();
        return;
      }
      if (event.target === window || !focused() || !leaving(event, OWN_KEYS)) return;
      if (!shutSeeker()) focusTo(false);
    };
    window.addEventListener("keydown", weighNotice, true);
    window.addEventListener("keydown", keyed);
    window.addEventListener(FOCUS_ASKED, flip);
    return () => {
      focusOffer(false);
      window.removeEventListener("keydown", weighNotice, true);
      window.removeEventListener("keydown", keyed);
      window.removeEventListener(FOCUS_ASKED, flip);
    };
  }, [able]);
  useEffect(() => () => focusTo(false), []);
  const filled = on && full;
  useEffect(() => {
    if (!filled) return;
    try {
      return fillWindow();
    } catch {
      return undefined;
    }
  }, [filled]);
  return on;
}

const counted = (many: number) => many.toLocaleString(locale());

const chosenWords = (page: Document | null): number => {
  const said = page?.getSelection()?.toString().trim() ?? "";
  return said ? said.split(/\s+/u).length : 0;
};

const typed = (page: Document) => {
  const chosen = page.getSelection();
  if (!chosen?.rangeCount || !chosen.isCollapsed) return null;
  const range = chosen.getRangeAt(0);
  const box = range.getClientRects()[0] ?? range.getBoundingClientRect();
  if (box.height) return box;
  const node = range.startContainer;
  const element = node instanceof Element ? node : node.parentElement;
  return element?.getBoundingClientRect() ?? null;
};

const caretAt = (page: Document): Element | null => {
  const node = page.getSelection()?.anchorNode;
  return node instanceof Element ? node : (node?.parentElement ?? null);
};

const placeIn = (one: Element) =>
  Array.prototype.indexOf.call(one.parentElement?.children ?? [], one) + 1;

const worded = (one: Element | null): one is Element =>
  Boolean(one?.matches(".cm-line") && one.textContent?.trim());

/** Every block but the one the caret stands in; in the Markdown view, every line out of its paragraph. */
const others = (page: Document): string => {
  const caret = caretAt(page);
  const line = caret?.closest(`${MARKDOWN} .cm-content > .cm-line`);
  if (line) {
    let [first, last] = [line, line];
    if (worded(line)) {
      while (worded(first.previousElementSibling)) first = first.previousElementSibling;
      while (worded(last.nextElementSibling)) last = last.nextElementSibling;
    }
    return `${MARKDOWN} .cm-content > :not(:nth-child(n+${placeIn(first)}):nth-child(-n+${placeIn(last)}))`;
  }
  const block = caret?.closest(".page > [data-at]");
  return block ? `.page > [data-at]:not(:nth-child(${placeIn(block)}))` : "";
};

// The day of the title and its ⋯ lie outside the page, and are as faint as the title they belong to.
const BESIDE_TITLE = [".page-dateline", ".page-more-row > button"];

const aside = (page: Document): boolean => {
  const caret = caretAt(page);
  const block = caret?.closest(`${MARKDOWN} .cm-content > .cm-line, .page > [data-at]`);
  return !block || placeIn(block) !== 1;
};

// A page drawn whole in a tall frame does not scroll itself; the box around the frame does.
const scrollerAround = (view: Window): HTMLElement | null => {
  for (let up = view.frameElement?.parentElement; up; up = up.parentElement) {
    const scrolls = /(auto|scroll)/.test(getComputedStyle(up).overflowY);
    if (scrolls && up.scrollHeight > up.clientHeight + 1) return up;
  }
  return null;
};

const HALF = "calc(50vh / var(--text-zoom, 1))";

/** The room a line needs to reach the middle: over the first and under the last, or `tall` px where the frame takes the page's height. */
export type FocusRoom = "around" | { readonly tall: number };

// The sheet pads its page from longer selectors than these, so the room has to insist.
const roomFor = (room: FocusRoom): string =>
  room === "around"
    ? `body { padding-block: ${HALF} !important; }\n.page-more-row { margin-top: ${HALF}; }`
    : `.page { padding-bottom: ${room.tall}px !important; }`;

const FAINT = "opacity: 0.5;";

/** `faint` is dimmed to half, which leaves the text at 3:1 or more on every paper; `untitled` when the title is among it. */
export const focusRules = (faint: string, room: FocusRoom | null, untitled = false): string =>
  [
    faint && `${faint} { ${FAINT} }`,
    ...(faint && untitled
      ? [
          `${BESIDE_TITLE.map((one) => `${one}:not(:hover, :focus-within)`).join(", ")} { ${FAINT} }`,
          `${BESIDE_TITLE.flatMap((one) => [one, `${one} *`]).join(", ")} { color: var(--tisty-ink) !important; }`,
        ]
      : []),
    room && roomFor(room),
  ]
    .filter(Boolean)
    .join("\n");

// The page watches its own body and its root's classes, so the mode writes one style of its own in the head.
const dressed = (page: Document, ways: FocusWays): (() => void) => {
  const view = page.defaultView;
  const style = page.createElement("style");
  style.id = STYLE;
  page.getElementById(STYLE)?.remove();
  page.head.append(style);
  const tall = () => page.documentElement.classList.contains("tall");
  const scroller = () => (tall() && view ? scrollerAround(view) : null);
  const rolled = (by: number) => {
    if (Math.abs(by) > 1) (scroller() ?? view)?.scrollBy({ top: by, behavior: "instant" });
  };
  const centred = () => {
    const box = typed(page);
    if (!box || !view) return;
    const line = box.top + box.height / 2;
    const outer = scroller();
    const at = outer?.getBoundingClientRect();
    const frame = view.frameElement?.getBoundingClientRect();
    rolled(
      outer && at && frame
        ? frame.top + line - (at.top + outer.clientHeight / 2)
        : line - view.innerHeight / 2,
    );
  };
  // Until the caret stands on the page there is no line to centre, and the room would only push the title down.
  let room: FocusRoom | null = null;
  const roomNow = (): FocusRoom | null => {
    if (!ways.typewriter || !view || (!room && !typed(page))) return room;
    if (!tall()) return "around";
    const outer = scrollerAround(view);
    const half = (outer?.clientHeight ?? window.innerHeight) / 2;
    return { tall: Math.ceil(half / zoomOf(page)) };
  };
  // The Markdown view draws only the lines in sight, so the places of its lines change as it scrolls.
  const lines = view ? new view.MutationObserver(() => lay()) : null;
  let watched: Element | null = null;
  const lay = () => {
    const content = page.querySelector(`${MARKDOWN} .cm-content`);
    if (ways.dim && content !== watched) {
      lines?.disconnect();
      if (content) lines?.observe(content, { childList: true });
      watched = content;
    }
    const opens = room === null;
    room = roomNow();
    // Scrolled far away, the Markdown view no longer draws the caret's line: then every line is another.
    const faint = others(page) || (content ? `${MARKDOWN} .cm-content > *` : "");
    const rules = focusRules(ways.dim ? faint : "", room, aside(page));
    if (style.textContent !== rules) style.textContent = rules;
    if (opens && room) centred();
  };
  const follows = () => {
    centred();
    // A sheet laid anew after the key moves the line once more.
    view?.requestAnimationFrame(centred);
  };
  // A press or a turn of the wheel leaves the page where the person put it, until a key moves the caret.
  let byHand = false;
  const handled = () => {
    byHand = true;
  };
  const keyed = () => {
    byHand = false;
  };
  const moved = () => {
    lay();
    if (ways.typewriter && !byHand) follows();
  };
  const resized = () => {
    lay();
    if (ways.typewriter && !byHand) follows();
  };
  lay();
  page.addEventListener("selectionchange", moved);
  page.addEventListener("pointerdown", handled, true);
  page.addEventListener("wheel", handled, { passive: true });
  page.addEventListener("keydown", keyed, true);
  view?.addEventListener("resize", resized);
  if (ways.typewriter) page.addEventListener("input", centred);
  return () => {
    page.removeEventListener("selectionchange", moved);
    page.removeEventListener("pointerdown", handled, true);
    page.removeEventListener("wheel", handled);
    page.removeEventListener("keydown", keyed, true);
    view?.removeEventListener("resize", resized);
    page.removeEventListener("input", centred);
    lines?.disconnect();
    const stood = typed(page)?.top;
    style.remove();
    const stands = typed(page)?.top;
    if (room && stood !== undefined && stands !== undefined) rolled(stands - stood);
  };
};

function FocusCount({ body, page }: { readonly body: string; readonly page: Document | null }) {
  const [resting, setResting] = useState(true);
  const [chosen, setChosen] = useState(0);
  const [words, setWords] = useState(() => wordsIn(body));
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    setResting(false);
    const rests = setTimeout(() => {
      setWords(wordsIn(body));
      setResting(true);
    }, RESTS);
    return () => clearTimeout(rests);
  }, [body]);
  useEffect(() => {
    if (!page) return;
    const chose = () => setChosen(chosenWords(page));
    chose();
    page.addEventListener("selectionchange", chose);
    return () => page.removeEventListener("selectionchange", chose);
  }, [page]);
  const said =
    chosen > 0
      ? fill("focusChosenWords", counted(chosen), counted(words))
      : perCount("focusWords", words, { count: counted(words) });
  return (
    <p
      aria-hidden="true"
      data-focus-count=""
      className={`pointer-events-none absolute right-5 bottom-3 z-10 text-[11.5px] text-faint tabular-nums transition-opacity duration-300 motion-reduce:transition-none ${
        resting ? "opacity-100" : "opacity-0"
      }`}
    >
      {said}
    </p>
  );
}

// What the mode adds to the sheet: the faint count and the chosen ways of writing, each gone with the mode.
export function Focused({ body, page }: { readonly body: string; readonly page: Document | null }) {
  const on = useFocused();
  const ways = useFocusWays();
  const writes = on && (ways.dim || ways.typewriter);
  useEffect(() => (page ? pageKeys(page) : undefined), [page]);
  useEffect(() => {
    if (!writes || !page?.head) return;
    return dressed(page, ways);
  }, [writes, page, ways]);
  return on && ways.count ? <FocusCount body={body} page={page} /> : null;
}

// The window already has one polite voice; a second live region would speak over it.
export function FocusSaid() {
  const on = useFocused();
  const say = useDeskActsIfAny()?.say;
  const was = useRef(on);
  useEffect(() => {
    if (was.current === on) return;
    was.current = on;
    say?.(on ? fill("focusEntered", FOCUS_KEY) : fill("focusLeft", FOCUS_KEY));
  }, [on, say]);
  return null;
}
