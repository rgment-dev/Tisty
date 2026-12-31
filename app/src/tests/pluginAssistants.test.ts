import type { Event } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("../featureFlags", async (original) => ({
  ...(await original<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("../api/plugins", () => ({
  pluginAssistants: vi.fn(),
  pluginStanding: vi.fn(async () => null),
}));
const core = vi.hoisted(() => ({ hears: [] as ((said: never) => void)[] }));
vi.mock("../api/events", () => ({
  onTold: async (word: string, then: (said: never) => void) => {
    if (word === "agentsDoor") core.hears.push(then);
    return () => void core.hears.splice(core.hears.indexOf(then), 1);
  },
}));

import type { OpenPlugin } from "../api/pluginOpened";
import { pluginAssistants, pluginStanding } from "../api/plugins";
import { onChange } from "../plugins/kept/lacking";
import { setOpen } from "../plugins/kept/opened";
import { asksPermissions, CHECK_METHOD } from "../plugins/permissions";

const assistants = vi.mocked(pluginAssistants);
const offs: (() => void)[] = [];

const hears = (plugin: string) => {
  const heard = vi.fn();
  offs.push(onChange(plugin, heard));
  return heard;
};

const turned = async () => {
  for (const hear of core.hears) hear({ payload: null } as Event<null> as never);
  await new Promise((done) => setTimeout(done, 0));
};

const check = () =>
  asksPermissions("acme", { methods: {}, grants: new Map() })[CHECK_METHOD].run({
    method: "tasks.list",
  });

beforeEach(() => {
  setOpen([{ id: "acme", name: "Acme", granted: [], speaksNext: true } as unknown as OpenPlugin]);
  assistants.mockReset();
  vi.mocked(pluginStanding).mockResolvedValue(null);
});

afterEach(() => {
  setOpen(null);
  for (const off of offs.splice(0)) off();
});

it.each([true, false, null])("permissions.check gives back what Rust says: %s", async (said) => {
  assistants.mockResolvedValue(said);
  expect(await check()).toEqual({ lacks: null, assistants: said });
  expect(assistants).toHaveBeenCalledExactlyOnceWith("acme");
});

it("refuses the check of a plugin that was stopped meanwhile", async () => {
  assistants.mockRejectedValue({ code: 4, message: "stopped" });
  await expect(check()).rejects.toMatchObject({ code: "stopped" });
});

it("tells every page of who may know, and nobody else, when the person turns it", async () => {
  const [one, other, blind] = [hears("reader"), hears("reader"), hears("blind")];
  assistants.mockImplementation(async (id) => (id === "reader" ? false : null));
  await turned();
  expect(one).toHaveBeenCalledOnce();
  expect(other).toHaveBeenCalledOnce();
  expect(blind).not.toHaveBeenCalled();
});

it("tells the rest when one of them is gone", async () => {
  const [gone, here] = [hears("gone"), hears("here")];
  assistants.mockImplementation(async (id) => {
    if (id === "gone") throw { code: 4, message: "stopped" };
    return true;
  });
  await turned();
  expect(gone).not.toHaveBeenCalled();
  expect(here).toHaveBeenCalledOnce();
});

it("hears the core once, however many pages there are, and no more once they are gone", async () => {
  hears("reader");
  hears("reader");
  hears("other");
  expect(core.hears).toHaveLength(1);
  for (const off of offs.splice(0)) off();
  await new Promise((done) => setTimeout(done, 0));
  expect(core.hears).toHaveLength(0);
});
