import { call } from "../../sdk/bridge.ts";

/** A text as a document of Tisty would show it. There is no document behind it. */
export const drawn = async (text: string): Promise<string> =>
  text === "" ? "" : (await call("texts.draw", { text })).html;

export const openLink = (text: string, link: number) => call("texts.openLink", { text, link });
