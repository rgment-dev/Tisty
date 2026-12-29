import type { OpenPlugin } from "../../api/pluginOpened";
import type { Methods } from "../bridge";
import type { Hand } from "../gesture";

/** The calls of one piece of the next minor that this window does more for than hand to Rust. */
export type Family = (plugin: OpenPlugin, hand: Hand, here: () => boolean) => Methods;
