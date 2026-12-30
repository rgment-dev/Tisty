import { onAsked } from "../sdk/bridge.ts";
import { tellMorning } from "./handlers/tell-morning.ts";
import { wordsIn } from "./words/index.ts";

onAsked("clock.rang", () => tellMorning(wordsIn(document.documentElement.lang)));
