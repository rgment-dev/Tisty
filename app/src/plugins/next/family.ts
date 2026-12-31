import type { OpenPlugin } from "../../api/pluginOpened";
import type { Hand } from "../kept/gesture";
import type { Methods } from "../kept/method";

/** The calls of one piece of the next minor that this window does more for than hand to Rust. */
export type Family = (plugin: OpenPlugin, hand: Hand, here: () => boolean) => Methods;
