import { onAsked } from "../sdk/bridge.ts";
import { shapedOf } from "./core/messages.ts";

onAsked("mirror.shape", ({ text }) => shapedOf(text));
