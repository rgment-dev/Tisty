import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

vi.mock("../api/plugins", () => ({ pluginSites: vi.fn() }));

import type { Kept } from "../api/pluginKeeping";
import { pluginSites } from "../api/plugins";
import { t } from "../locales";
import PluginSites from "../ui/PluginSites";

const sites = vi.mocked(pluginSites);
const kept = {} as Kept;
const shown = (onTake = vi.fn(), working = false) => {
  render(<PluginSites id="acme" kept={kept} working={working} onTake={onTake} />);
  return onTake;
};

afterEach(() => {
  cleanup();
  sites.mockReset();
});

it("lists the sites a plugin opens without asking, and takes back the one pressed", async () => {
  sites.mockResolvedValue(["a.example", "b.example"]);
  const onTake = shown();

  const take = await screen.findByRole("button", { name: `${t("pluginApprovedTake")}: b.example` });
  expect(screen.getByText(t("pluginSites"))).toBeTruthy();
  fireEvent.click(take);

  expect(sites).toHaveBeenCalledExactlyOnceWith("acme");
  expect(onTake).toHaveBeenCalledExactlyOnceWith("b.example");
});

it("says nothing with none, or when they could not be read", async () => {
  sites.mockResolvedValueOnce([]);
  shown();
  sites.mockRejectedValueOnce(new Error("gone"));
  shown();
  await vi.waitFor(() => expect(sites).toHaveBeenCalledTimes(2));

  expect(screen.queryByText(t("pluginSites"))).toBeNull();
});
