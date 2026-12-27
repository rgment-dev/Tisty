import { renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const said = vi.hoisted(() => ({
  carried: [] as string[],
  runs: true,
  kept: (() => Promise.reject({ code: "gone" })) as () => Promise<unknown>,
  read: 0,
}));

vi.mock("../api/pluginKeeping", async (real) => ({
  ...(await real<typeof import("../api/pluginKeeping")>()),
  pluginKept: () => said.kept(),
}));
vi.mock("../api/plugins", async (real) => ({
  ...(await real<typeof import("../api/plugins")>()),
  pluginsRun: async () => said.runs,
  officialsCarried: async () => {
    said.read += 1;
    return said.carried;
  },
}));

import { adopt, t } from "../locales";
import { useShutting } from "../plugins/whereabouts";

const row = (over: Record<string, unknown> = {}) => ({
  row: {
    id: "agents",
    name: "Agents",
    standing: "ready",
    stopped: false,
    failed: false,
    turnedOff: false,
    withdrawn: null,
    why: null,
    off: [],
    granted: [],
    ...over,
  },
  paused: null,
});

const GONE = () => Promise.reject({ code: "gone" });
const UNREAD = () => Promise.reject({ code: "unreadable" });
const HERE = async () => row();
const STOPPED = async () => row({ stopped: true });

const settled = async () => {
  const { result } = renderHook(() => useShutting("agents"));
  await waitFor(() => expect(said.read).toBe(1));
  await new Promise((later) => setTimeout(later, 5));
  return result;
};

beforeEach(() => {
  adopt("en");
  said.carried = [];
  said.runs = true;
  said.kept = GONE;
  said.read = 0;
});

describe("why one of Tisty's own plugins is shut", () => {
  it.each([true, false])(
    "is nothing to tell when it is neither installed nor carried: plugins run %s",
    async (runs) => {
      said.runs = runs;
      expect((await settled()).current).toBeNull();
    },
  );

  it.each([
    ["carried and not laid down", GONE, ["agents"], "pluginNotRead"],
    ["carried and installed", HERE, ["agents"], "pluginNotRead"],
    ["installed and not carried", HERE, [], "pluginNotReadInstall"],
    ["not carried, with a record that fails to read", UNREAD, [], "pluginNotReadInstall"],
    ["installed while the copy carries another", HERE, ["diary"], "pluginNotReadInstall"],
  ] as const)("promises what this copy can do when %s", async (_, kept, carried, word) => {
    said.kept = kept;
    said.carried = [...carried];
    const { current } = await settled();

    expect(current?.whys).toEqual([t(word)]);
    expect(current?.back?.label).toBe(t("tryAgain"));
  });

  it.each([[["agents"]], [[]]])("tells its own reason first, carried %s", async (carried) => {
    said.kept = STOPPED;
    said.carried = carried;
    const { current } = await settled();

    expect(current?.whys).toEqual([t("pluginStoppedWhy")]);
    expect(current?.back?.label).toBe(t("pluginTurnOn"));
  });

  it("says no plugin runs here for one that is carried, with no way back", async () => {
    said.runs = false;
    said.carried = ["agents"];

    expect((await settled()).current).toEqual({ whys: [t("pluginNoUnsupported")], back: null });
  });
});
