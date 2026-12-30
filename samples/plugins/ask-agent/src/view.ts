import type { TalkRead } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { ask, endTalk, follow, openTalk } from "./api/agents.ts";
import { keep } from "./api/docs.ts";
import { drawn, openLink } from "./api/texts.ts";
import { documentOf, lastAnswer } from "./core/answer.ts";
import { askView } from "./ui/ask.ts";
import { wordsIn } from "./words/index.ts";

let talk: string | null = null;
let read: TalkRead | null = null;
let html = "";
let kept: string | null = null;
let isAsking = false;
let leave = () => {};

const words = () => wordsIn(document.documentElement.lang);
const answer = () => lastAnswer(read?.items ?? []);
const why = made("p", { className: "trouble", role: "alert" });

const drawAsk = askView({
  ask: (question) => tried(() => put(question)),
  close: () => tried(async () => talk !== null && endTalk(talk)),
  keep: () => tried(keepAnswer),
  openLink: (link) => tried(() => openLink(answer()?.text ?? "", link)),
});

/** Does it, and says why when it could not be done. */
async function tried(work: () => Promise<unknown>) {
  why.replaceChildren();
  try {
    await work();
  } catch (error) {
    tell(error);
  }
  draw();
}

function tell(error: unknown) {
  why.replaceChildren(saidOf(error) ?? words().failed);
  draw();
}

async function put(question: string) {
  isAsking = true;
  draw();
  try {
    if (talk === null || read?.state === "closed") talk = await begin();
    if (talk !== null) await ask(talk, question);
  } finally {
    isAsking = false;
  }
}

async function begin(): Promise<string | null> {
  const opened = await openTalk();
  if (opened === null) return null;
  leave();
  read = null;
  leave = await follow(opened, hear);
  return opened;
}

function hear(now: TalkRead | null) {
  // One that can no longer be read keeps what was said in it.
  read = now ?? (read && { ...read, state: "closed" });
  draw();
  drawAnswer().catch(tell);
}

let isDrawing = false;
let isStale = false;

/** Has Tisty draw the answer again. What is said while it draws goes in the next one, and not one by one. */
async function drawAnswer() {
  isStale = true;
  if (isDrawing) return;
  isDrawing = true;
  try {
    while (isStale) {
      isStale = false;
      html = await drawn(answer()?.text ?? "");
      draw();
    }
  } finally {
    isDrawing = false;
  }
}

async function keepAnswer() {
  const now = answer();
  if (now === null) return;
  await keep(documentOf(now));
  kept = now.text;
}

function draw() {
  const now = answer();
  const text = now?.text ?? "";
  const isWhole = text !== "" && (read?.state === "resting" || read?.state === "closed");
  const shown = {
    state: read?.state ?? null,
    html,
    notice: now?.notice ?? null,
    isWorthKeeping: isWhole && kept !== text,
    isKept: isWhole && kept === text,
    isAsking,
  };
  place(document.body, [why.hasChildNodes() ? why : null, ...drawAsk(shown, words())]);
}

// A drawing wears the light or the dark there was when it was made.
onAsked("look.changed", () => void drawAnswer().catch(tell));
// It brings the language the page speaks.
await hello;
draw();
