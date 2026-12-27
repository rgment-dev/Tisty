import { onAsked } from "../sdk/bridge.ts";
import { oneAtATime } from "../sdk/line.ts";
import { check } from "./handlers/check.ts";

const LOOK_MS = 60_000;
let isAsked = false;

const look = oneAtATime(() => {
  const now = isAsked;
  isAsked = false;
  return check(now);
});

function lookNow() {
  isAsked = true;
  look();
}

// What stopped it may be mended by now.
onAsked("settings.changed", lookNow);
onAsked("permissions.changed", lookNow);
// Tisty keeps this page open, as the manifest says `awake`. A computer that slept catches up here.
setInterval(look, LOOK_MS);
// It opens with Tisty, and again when the person gives back a permission.
lookNow();
