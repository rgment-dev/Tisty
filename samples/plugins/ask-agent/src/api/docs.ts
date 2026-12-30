import { call } from "../../sdk/bridge.ts";

export const keep = (text: string) => call("docs.create", { text });
