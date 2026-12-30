import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { LeftText } from "../api/pluginKeeping";
import { fill, perCount, t } from "../locales";
import { asksSure } from "../sure";
import PluginsLeft from "../ui/PluginsLeft";

const ipc = vi.hoisted(() => ({
  left: [] as unknown[],
  gone: [] as unknown[],
  copied: [] as string[],
  broken: false,
}));

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeText: (text: string) => Promise.resolve(void ipc.copied.push(text)),
  writeHtml: () => Promise.resolve(),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: { ids: string[] }) => {
    if (cmd !== "plugins_left_let_go") return Promise.resolve(ipc.left);
    if (ipc.broken) return Promise.reject(new Error(cmd));
    ipc.gone.push(args.ids);
    ipc.left = ipc.left.filter((one) => !args.ids.includes((one as LeftText).id));
    return Promise.resolve();
  },
}));

const text = (id: string, over: Partial<LeftText> = {}): LeftText => ({
  id,
  plugin: "Tidy",
  to: "doc",
  title: "Trip",
  text: `words of ${id}`,
  at: "2026-12-29T17:20:00Z",
  ...over,
});

let sure: string[] = [];
let yes = true;

beforeEach(() => {
  sure = [];
  yes = true;
  ipc.gone = [];
  ipc.copied = [];
  ipc.broken = false;
  asksSure((said) => {
    sure.push(said);
    return Promise.resolve(yes);
  });
});
afterEach(() => asksSure(null));

const named = (word: string, place: string) =>
  screen.findByRole("button", { name: `${word}: ${place}` });

it("shows nothing when no plugin left a text", async () => {
  ipc.left = [];
  const { container } = render(<PluginsLeft from={null} />);
  await waitFor(() => expect(container.textContent).toBe(""));
});

it("shows where each text was going, and the text itself to read and copy", async () => {
  ipc.left = [
    text("a"),
    text("b", { to: "new", title: null }),
    text("c", { title: null }),
    text("d", { title: "" }),
  ];
  render(<PluginsLeft from={null} />);

  await named(t("pluginLeftSee"), t("pluginLeftNew"));
  await named(t("pluginLeftSee"), t("pluginLeftNoDoc"));
  await named(t("pluginLeftSee"), t("untitledDoc"));
  expect(screen.queryByText("words of a")).toBeNull();
  await userEvent.click(await named(t("pluginLeftSee"), "Trip"));
  expect(screen.getByText("words of a")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: t("copyIt") }));
  await waitFor(() => expect(ipc.copied).toEqual(["words of a"]));
  await userEvent.click(await named(t("pluginLeftHide"), "Trip"));
  expect(screen.queryByText("words of a")).toBeNull();
});

it("lets go of one or of all only on a yes, and says it was done", async () => {
  ipc.left = [text("a"), text("b", { title: "Home" }), text("c", { title: "Work" })];
  render(<PluginsLeft from={null} />);

  yes = false;
  await userEvent.click(await named(t("pluginLeftDelete"), "Trip"));
  expect(sure).toEqual([fill("pluginLeftSure", "Tidy")]);
  expect(ipc.gone).toEqual([]);

  yes = true;
  await userEvent.click(await named(t("pluginLeftDelete"), "Trip"));
  expect(await screen.findByText(t("pluginLeftGone"))).toBeTruthy();
  await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(2));
  await userEvent.click(screen.getByRole("button", { name: t("pluginLeftDeleteAll") }));
  expect(sure[2]).toBe(perCount("pluginLeftSureAll", 2));
  const left = screen.getByRole("region", { name: t("pluginLeft") });
  await waitFor(() => expect(within(left).queryByRole("list")).toBeNull());
  expect(screen.getByText(t("pluginLeftGoneAll"))).toBeTruthy();
  expect(ipc.gone).toEqual([["a"], ["b", "c"]]);
});

it("keeps a text that another plugin left while it was asking about all", async () => {
  ipc.left = [text("a"), text("b", { title: "Home" })];
  render(<PluginsLeft from={null} />);
  asksSure(() => {
    ipc.left = [...ipc.left, text("late", { title: "Late" })];
    return Promise.resolve(true);
  });
  await userEvent.click(await screen.findByRole("button", { name: t("pluginLeftDeleteAll") }));
  await named(t("pluginLeftSee"), "Late");
  expect(screen.getAllByRole("listitem")).toHaveLength(1);
});

it("keeps showing a text that could not be deleted, and says so", async () => {
  ipc.left = [text("a")];
  ipc.broken = true;
  render(<PluginsLeft from={null} />);
  await userEvent.click(await named(t("pluginLeftDelete"), "Trip"));
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(screen.getAllByRole("listitem")).toHaveLength(1);
});
