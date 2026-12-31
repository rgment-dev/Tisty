import { CALL_TIMEOUT_MS } from "./bridge";

// Short of what Rust takes for a window held by a plugin, so a slow one is never taken for a crash.
export const STARTS_WITHIN_MS = 5_000;
// Short of what Rust waits, or its answer would come to nobody.
export const OPENING_MS = STARTS_WITHIN_MS + CALL_TIMEOUT_MS;
