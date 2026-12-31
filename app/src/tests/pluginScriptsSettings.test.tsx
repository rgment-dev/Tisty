import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";

vi.mock("../api/pluginScripts", () => ({ pluginScripts: vi.fn() }));

import { pluginScripts, type ScriptSeen } from "../api/pluginScripts";
import { t } from "../locales";
import PluginScripts from "../ui/PluginScripts";

const found = vi.mocked(pluginScripts);
const one = (name: string, state: ScriptSeen["state"]): ScriptSeen => ({
  name,
  state,
  at: null,
  distro: null,
  taken: false,
  allowed: true,
});

const draw = () => {
  const [onPause, onTake] = [vi.fn(), vi.fn()];
  render(
    <PluginScripts id="acme" kept={{} as Kept} working={false} onPause={onPause} onTake={onTake} />,
  );
  return { onPause, onTake };
};

const press = async (word: Parameters<typeof t>[0], name: string) =>
  userEvent.click(await screen.findByRole("button", { name: `${t(word)}: ${name}` }));

afterEach(cleanup);

it("lets the person pause, let go on and take back each script a plugin may have run", async () => {
  found.mockResolvedValue([
    one("a.sh", "ready"),
    one("b.sh", "paused"),
    one("c.sh", "place-missing"),
    { ...one("d.sh", "ready"), allowed: false },
    { ...one("e.sh", "place-missing"), taken: true },
  ]);
  const { onPause, onTake } = draw();

  await press("pluginScriptPause", "a.sh");
  await press("pluginScriptResume", "b.sh");
  await press("pluginApprovedTake", "c.sh");

  expect(onPause.mock.calls).toEqual([
    ["a.sh", true],
    ["b.sh", false],
  ]);
  expect(onTake.mock.calls).toEqual([["c.sh"]]);
  expect(screen.getByText(t("pluginScriptPlaceMissing"))).toBeTruthy();
  expect(screen.getByText(t("pluginScriptNotAllowed"))).toBeTruthy();
  expect(screen.getByText(t("pluginScriptPlaceTaken"))).toBeTruthy();
  for (const name of ["c.sh", "d.sh", "e.sh"])
    expect(screen.queryByRole("button", { name: `${t("pluginScriptPause")}: ${name}` })).toBeNull();
});

it("says nothing of a plugin with none", async () => {
  found.mockResolvedValue([]);
  draw();
  await vi.waitFor(() => expect(found).toHaveBeenCalled());
  expect(screen.queryByText(t("pluginScriptsApproved"))).toBeNull();
});
