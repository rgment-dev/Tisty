import { type PluginSend, pluginSend } from "../../api/plugins";
import { useOnScreen } from "./onScreen";

const read = () => pluginSend();

/** What a plugin would send, until the person says yes or no to it. */
export const useSending = (): PluginSend | null => useOnScreen("pluginSend", read);
