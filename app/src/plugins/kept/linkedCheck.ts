import type { OpenPlugin } from "../../api/pluginOpened";
import { called } from "./called";
import type { Methods } from "./method";
import { LINKED, linkedOf } from "./methodPermissions";

export const CHECK_LINKED = "linked.check";

export const checks = (plugin: Pick<OpenPlugin, "id" | "granted" | "off">): Methods => ({
  [CHECK_LINKED]: {
    permission: linkedOf(plugin),
    beside: LINKED,
    run: (args, signal) => called(plugin.id, CHECK_LINKED, args, signal),
  },
});
