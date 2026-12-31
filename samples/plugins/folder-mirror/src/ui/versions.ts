import type { VersionCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

/** What the person lets the plugin do with the versions Tisty keeps. */
export interface Past {
  /** The document whose versions show, or null. */
  readonly doc: string | null;
  readonly versions: readonly VersionCard[];
  readonly mayRead: boolean;
  readonly mayGoBack: boolean;
}

export interface PastActions {
  goBack(version: VersionCard): void;
  /** Shows the versions of a document, or none. */
  show(doc: string | null): void;
}

const whenOf = ({ at }: VersionCard): string =>
  new Date(at).toLocaleString(document.documentElement.lang, {
    dateStyle: "medium",
    timeStyle: "short",
  });

function row(goBack: PastActions["goBack"], first: VersionCard) {
  let version = first;
  const when = made("span");
  const back = made("button", { type: "button", onclick: () => goBack(version) });
  const one = made("li");
  return (now: VersionCard, mayGoBack: boolean, words: Words) => {
    version = now;
    say(when, now.name === null ? whenOf(now) : `${now.name} · ${whenOf(now)}`);
    say(back, words.goBack);
    place(one, [when, mayGoBack ? back : null]);
    return one;
  };
}

/** The versions of one document, or nothing while another one shows its own. */
export function versionsView(actions: PastActions) {
  let doc: string | null = null;
  let isOpen = false;
  const toggle = made("button", {
    type: "button",
    onclick: () => actions.show(isOpen ? null : doc),
  });
  const none = made("p");
  const rows = made("ul", { className: "versions" });
  const drawRows = each(
    ({ of }: VersionCard) => JSON.stringify(of),
    (version) => row(actions.goBack, version),
  );
  return (of: string | null, past: Past, words: Words): HTMLElement[] => {
    doc = of;
    isOpen = of !== null && past.doc === of;
    if (of === null || !past.mayRead) return [];
    say(toggle, words.versions);
    toggle.setAttribute("aria-expanded", String(isOpen));
    if (!isOpen) return [toggle];
    say(none, words.noVersions);
    place(rows, drawRows(past.versions, past.mayGoBack, words));
    return [toggle, past.versions.length === 0 ? none : rows];
  };
}
