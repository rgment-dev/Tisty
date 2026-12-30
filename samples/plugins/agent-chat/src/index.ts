import { onCommands } from "../sdk/bridge.ts";
import { talk } from "./handlers/talk.ts";

onCommands({ talk });
