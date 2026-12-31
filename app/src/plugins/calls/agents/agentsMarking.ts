import { AGENTS_CHANGED } from "../../../agentsSync";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { called } from "../../kept/called";
import { type Hand, handless } from "../../kept/gesture";
import type { Methods } from "../../kept/method";

export const MARK_METHOD = "agents.setMeterMark";

// A mark also quiets what Tisty warns of a hook, so only the person's own hand puts it.
export const marksHooks = (plugin: OpenPlugin, hand: Hand): Methods => ({
  [MARK_METHOD]: {
    permission: "agents.hooks",
    patient: true,
    run: async (args, signal) => {
      const claim = await hand.claim();
      if (!claim?.()) throw handless();
      const said = await called(plugin.id, MARK_METHOD, args, signal);
      window.dispatchEvent(new Event(AGENTS_CHANGED));
      return said;
    },
  },
});
