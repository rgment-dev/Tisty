import { hello, onAsked } from "../sdk/bridge.ts";
import { openSettings, readState } from "./api/tisty.ts";
import type { State } from "./core/state.ts";
import { check } from "./handlers/check.ts";
import { status } from "./ui/status.ts";
import { wordsIn } from "./words/index.ts";

const REFRESH_MS = 5_000;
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
// The page that checks by itself cannot tell this one, so what it kept is read again.
setInterval(refresh, REFRESH_MS);
