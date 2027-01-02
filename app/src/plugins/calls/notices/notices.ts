import { focused } from "../../../focusing";
import { called } from "../../kept/called";
import type { Methods } from "../../kept/method";

export const NOTICE_METHOD = "notices.show";

export function notices(plugin: string): Methods {
  return {
    [NOTICE_METHOD]: {
      permission: NOTICE_METHOD,
      run: async (args, signal) => {
        if (focused()) return { shown: false };
        await called(plugin, NOTICE_METHOD, args, signal);
        return { shown: true };
      },
    },
  };
}
