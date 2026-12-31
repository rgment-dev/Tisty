import { beforeEach, describe, expect, it, vi } from "vitest";

const asked = vi.hoisted(() => ({ kept: null as unknown, did: [] as string[] }));
vi.mock("../api/pluginKeeping", async (real) => ({
  ...(await real<typeof import("../api/pluginKeeping")>()),
  pluginKept: async () => {
    if (!asked.kept) throw new Error("unread");
    return asked.kept;
  },
  pluginTurnOn: async (id: string) => void asked.did.push(`on ${id}`),
}));
vi.mock("../plugins/running/health", async (real) => ({
  ...(await real<typeof import("../plugins/running/health")>()),
  reopened: async () => void asked.did.push("reopened"),
}));

import { backAgain } from "../plugins/running/whereabouts";

const row = (over: Record<string, unknown>) => ({
  id: "ideas",
  standing: "ready",
  stopped: false,
  provenance: "reviewedToChangeTisty",
  ...over,
});

beforeEach(() => {
  asked.kept = null;
  asked.did = [];
});

describe("a plugin the capture waits for", () => {
  it("is turned on again when it had stopped, and opened with the rest", async () => {
    asked.kept = { row: row({ stopped: true }), paused: null };
    await backAgain("ideas");

    expect(asked.did).toEqual(["on ideas", "reopened"]);
  });

  it.each(["reviewed", "listed", "loose"])(
    "is turned on again too when it is one of others that is %s",
    async (provenance) => {
      asked.kept = { row: row({ stopped: true, provenance }), paused: null };
      await backAgain("notebook");

      expect(asked.did).toEqual(["on notebook", "reopened"]);
    },
  );

  it.each(["reviewedToChangeTisty", "listed"])(
    "is never turned on when the person turned it off, %s",
    async (provenance) => {
      asked.kept = { row: row({ stopped: true, turnedOff: true, provenance }), paused: null };
      await backAgain("ideas");

      expect(asked.did).toEqual(["reopened"]);
    },
  );

  it.each(["reviewedToChangeTisty", "listed"])(
    "is never turned on over a withdrawal that waits for the person, %s",
    async (provenance) => {
      const withdrawn = { reason: "vulnerable", why: null, on: "2026-12-01" };
      asked.kept = { row: row({ stopped: true, withdrawn, provenance }), paused: null };
      await backAgain("ideas");

      expect(asked.did).toEqual(["reopened"]);
    },
  );

  it("is still tried when nothing of it can be read", async () => {
    await backAgain("ideas");

    expect(asked.did).toEqual(["reopened"]);
  });
});
