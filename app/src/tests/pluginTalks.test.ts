import { expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const { called } = vi.hoisted(() => ({ called: vi.fn() }));
vi.mock("../plugins/methods", () => ({ called }));

import { t } from "../locales";
import { handOf } from "../plugins/gesture";
import { talks } from "../plugins/next/talks";

const plugin = { id: "acme", name: "Acme" } as unknown as OpenPlugin;
const methods = (pressed: boolean) =>
  talks(
    plugin,
    handOf(() => pressed),
    () => true,
  );

it("says what Tisty tells of a conversation in the person's language, and leaves the rest as it came", async () => {
  const said = { kind: "said", id: "1", text: "hello" };
  const word = { kind: "notice", id: "2", text: "", word: "stopped" };
  const own = { kind: "notice", id: "3", text: "in the agent's words" };
  called.mockResolvedValueOnce({ talk: "a", items: [said, word, own], next: "4" });

  const told = await methods(false)["talks.get"]?.run({ talk: "a" });

  const notice = { kind: "notice", id: "2", text: t("pluginTalkStopped") };
  expect(told).toEqual({ talk: "a", items: [said, notice, own], next: "4" });
});

it("starts no agent to look at it unless the person pressed something", async () => {
  await expect(methods(false)["talks.check"]?.run({})).rejects.toMatchObject({ message: "denied" });
  expect(called).not.toHaveBeenCalled();
});
