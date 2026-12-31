import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: false,
}));
vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginLink: vi.fn(),
  pluginSees: vi.fn(),
}));
vi.mock("../api/app", () => ({ copied: vi.fn(), openLink: vi.fn() }));
vi.mock("../api/pluginKeeping", () => ({ pluginConfigure: vi.fn() }));

import { handOf } from "../plugins/kept/gesture";
import { setOpen } from "../plugins/kept/opened";
import { OPEN_METHOD, opens, setViewOpener } from "../plugins/running/opening";

afterEach(() => {
  setViewOpener(null);
  setOpen(null);
});

describe("ui.open with a view while the next API is off", () => {
  it.each([
    { kind: "view", id: "main" },
    { kind: "view", id: "main", beside: true },
  ])("refuses %j as invalid and opens nothing", async (args) => {
    const viewed = vi.fn();
    setViewOpener(viewed);
    setOpen([
      {
        id: "viewer",
        name: "Viewer",
        contributes: {
          commands: [],
          views: [{ id: "main", title: "Main", icon: "puzzle", entry: "ui/view.html" }],
          bars: [],
          blocks: [],
        },
        granted: ["ui.open", "ui.views"],
        speaksNext: true,
      },
    ]);
    const open = opens(
      "viewer",
      () => true,
      handOf(() => true),
    )[OPEN_METHOD];

    await expect(open.run(args)).rejects.toMatchObject({ code: "invalid" });
    expect(viewed).not.toHaveBeenCalled();
  });
});
