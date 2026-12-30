import type { TalkState } from "tisty-api";
import { made, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

export interface Shown {
  readonly state: TalkState | null;
  /** The answer as Tisty drew it. */
  readonly html: string;
  /** What Tisty told of it, or null. */
  readonly notice: string | null;
  /** Whether the answer is whole and not kept yet. */
  readonly isWorthKeeping: boolean;
  readonly isKept: boolean;
  /** Whether a question is on its way to the field of Tisty. */
  readonly isAsking: boolean;
}

interface Actions {
  ask(question: string): void;
  close(): void;
  keep(): void;
  openLink(link: number): void;
}

/** Draws where the person asks and, under it, the last answer. */
export function askView(actions: Actions) {
  const field = made("textarea");
  // No form: the page of a plugin is kept apart, and there the browser sends none.
  const send = made("button", {
    type: "button",
    className: "main",
    onclick: () => {
      if (field.value.trim() !== "") actions.ask(field.value);
    },
  });
  const close = made("button", { type: "button", onclick: actions.close });
  const keep = made("button", { type: "button", onclick: actions.keep });
  const question = made("div", { className: "ask" }, field, send);
  const answer = made("div", { className: "tisty-words" });
  const state = made("p", { role: "status" });
  const notice = made("p");
  let drawn = "";
  answer.onclick = (event) => {
    const link = (event.target as Element).closest<HTMLElement>("[data-link]");
    if (link === null) return;
    event.preventDefault();
    actions.openLink(Number(link.dataset.link));
  };

  return (now: Shown, words: Words): (HTMLElement | null)[] => {
    field.ariaLabel = words.question;
    field.placeholder = words.question;
    say(send, words.ask);
    send.disabled = now.isAsking;
    say(close, words.close);
    say(keep, words.keep);
    if (now.html !== drawn) answer.innerHTML = now.html;
    drawn = now.html;
    say(state, now.isKept ? words.kept : now.state === null ? "" : words.state[now.state]);
    say(notice, now.notice ?? "");
    const isOpen = now.state !== null && now.state !== "closed";
    return [
      question,
      state,
      now.notice === null ? null : notice,
      answer,
      now.isWorthKeeping ? keep : null,
      isOpen ? close : null,
    ];
  };
}
