import type { TreeShown } from "../../kept/trees";
import { commandSaid } from "./pluginChoices";

export const mayAdd = ({ plugin }: TreeShown): boolean => plugin.granted.includes("ui.commands");

export const runAdd = (
  { plugin }: TreeShown,
  command: string,
  choice: string | undefined,
  failWith: (text: string) => void,
): void => commandSaid(plugin, choice === undefined ? { command } : { command, choice }, failWith);
