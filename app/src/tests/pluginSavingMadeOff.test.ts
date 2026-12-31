import { describe, expect, it, vi } from "vitest";

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: false,
}));
vi.mock("../api/plugins", () => ({ pluginSave: vi.fn(), pluginSaveMade: vi.fn() }));

import { pluginSave, pluginSaveMade } from "../api/plugins";
import { handOf } from "../plugins/kept/gesture";
import { SAVE_METHOD, saves } from "../plugins/saving";

const run = (args: unknown) =>
  saves(
    { id: "my-plugin" },
    () => true,
    handOf(() => true),
    () => "Doc",
  )[SAVE_METHOD].run(args);

describe("saving a made file while the next API is off", () => {
  it.each([
    ...["gif", "webp", "json", "ics", "opml", "html", "zip", "epub", "xlsx"].flatMap((kind) => [
      { kind, text: "x" },
      { kind, bytes: "eA==" },
    ]),
    { kind: "txt", bytes: "eA==" },
    { kind: "txt", text: "x", bytes: "eA==" },
    { kind: "svg", bytes: "eA==" },
  ])("refuses %j as invalid and asks nothing", async (args) => {
    await expect(run(args)).rejects.toMatchObject({ code: "invalid" });
    expect(pluginSave).not.toHaveBeenCalled();
    expect(pluginSaveMade).not.toHaveBeenCalled();
  });
});
