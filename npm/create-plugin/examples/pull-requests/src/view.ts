import { hello, onAsked } from "../sdk/bridge.ts";
import { openSettings, readState, watchState } from "./api/tisty.ts";
import type { State } from "./core/state.ts";
import { check } from "./handlers/check.ts";
import { status } from "./ui/status.ts";
import { wordsIn } from "./words/index.ts";

let state: State | null = null;
let isChecking = false;

const drawStatus = status(document.body, { checkNow, openSettings });
const draw = () => drawStatus({ state, isChecking }, wordsIn(document.documentElement.lang));

async function refresh() {
  state = await readState();
  draw();
}

async function checkNow() {
  if (isChecking) return;
  isChecking = true;
  draw();
  try {
    await check(true);
  } finally {
    isChecking = false;
    await refresh();
  }
}

onAsked("look.changed", draw);
await hello;
await refresh();
// The page that checks by itself keeps how it went, and this one hears it.
watchState((kept) => {
  state = kept;
  draw();
});
