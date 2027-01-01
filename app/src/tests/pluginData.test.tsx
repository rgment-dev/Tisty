import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { DataKept, DataPart, Kept, Staying } from "../api/pluginKeeping";
import { weigh } from "../format";
import { fill, perCount, t, told } from "../locales";
import { asksSure } from "../sure";
import PluginData from "../ui/PluginData";
import { type Said, useRemoving } from "../ui/PluginRemoving";

const ipc = vi.hoisted(() => ({
  data: null as unknown,
  staying: null as unknown,
  scripts: [] as unknown,
  broken: false,
}));

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) =>
    ipc.broken
      ? Promise.reject(new Error(cmd))
      : Promise.resolve(
          cmd === "plugin_staying"
            ? ipc.staying
            : cmd === "plugin_scripts"
              ? ipc.scripts
              : ipc.data,
        ),
}));

const holding = (here: number, synced: number): DataKept => ({
  here: { keys: here > 0 ? 1 : 0, bytes: here },
  synced: { keys: synced > 0 ? 1 : 0, bytes: synced },
  byHand: { keys: 0, bytes: 0 },
  taken: synced / 2,
  most: 1024 * 1024,
});

let sure: string[] = [];
let yes = true;

beforeEach(() => {
  sure = [];
  yes = true;
  ipc.broken = false;
  ipc.scripts = [];
  ipc.staying = { versions: 0, unsaved: 0, proposed: 0, calls: 0 } satisfies Staying;
  asksSure((said) => {
    sure.push(said);
    return Promise.resolve(yes);
  });
});
afterEach(() => asksSure(null));

const section = (onClear: (part: DataPart) => void) =>
  render(
    <PluginData
      id="acme.tidy"
      name="Tidy"
      kept={{} as unknown as Kept}
      working={false}
      onClear={onClear}
    />,
  );

it("shows how much it saved for every computer and of how much, and lets go of it only on a yes", async () => {
  ipc.data = holding(2_048, 4_096);
  const cleared: DataPart[] = [];
  section((part) => cleared.push(part));

  const all = (await screen.findByText(t("pluginDataAll"))).closest("li") as HTMLElement;
  const [name, counts, most] = [weigh(4_096), weigh(2_048), weigh(1024 * 1024)];
  expect(all.textContent).toContain(told("pluginDataCounts", { name, counts, most }));
  yes = false;
  await userEvent.click(within(all).getByRole("button"));
  expect(sure).toEqual([fill("pluginDataClearAll", "Tidy")]);
  expect(cleared).toEqual([]);

  yes = true;
  await userEvent.click(within(all).getByRole("button"));
  const here = screen.getByText(t("pluginDataHere")).closest("li") as HTMLElement;
  await userEvent.click(within(here).getByRole("button"));
  await waitFor(() => expect(cleared).toEqual(["synced", "here"]));
  expect(sure[2]).toBe(fill("pluginDataClearHere", "Tidy"));
});

it("shows apart what one installed by hand saved, and lets go of that alone", async () => {
  ipc.data = { ...holding(0, 0), byHand: { keys: 2, bytes: 4_096 } };
  const cleared: DataPart[] = [];
  section((part) => cleared.push(part));

  const row = (await screen.findByText(t("pluginDataByHand"))).closest("li") as HTMLElement;
  expect(row.textContent).toContain(weigh(4_096));
  expect(screen.queryByText(t("pluginDataAll"))).toBeNull();
  await userEvent.click(within(row).getByRole("button"));
  await waitFor(() => expect(cleared).toEqual(["byHand"]));
  expect(sure).toEqual([fill("pluginDataClearByHand", "Tidy")]);
});

it("tells of its limit alone when all it saved for every computer counts for it", async () => {
  ipc.data = { ...holding(0, 4_096), taken: 4_096 };
  section(() => {});
  const all = (await screen.findByText(t("pluginDataAll"))).closest("li") as HTMLElement;
  expect(all.textContent).toContain(fill("pluginDataMost", weigh(4_096), weigh(1024 * 1024)));
});

it("says nothing of one that saved nothing", async () => {
  ipc.data = holding(0, 0);
  const { container } = section(() => {});
  await waitFor(() => expect(container.textContent).toBe(""));
});

function Asker({ onSaid }: { onSaid: (said: Said | null) => void }) {
  const { ask, dialog } = useRemoving();
  const press = () =>
    void ask({ id: "acme.tidy", name: "Tidy", back: true }).then(onSaid, () => onSaid(null));
  return (
    <>
      <button type="button" onClick={press}>
        go
      </button>
      {dialog}
    </>
  );
}

const asked = async () => {
  const said: (Said | null)[] = [];
  render(<Asker onSaid={(one) => said.push(one)} />);
  await userEvent.click(screen.getByRole("button", { name: "go" }));
  return said;
};

it("tells what stays once it is gone, with nothing to tick", async () => {
  ipc.data = { ...holding(0, 0), byHand: { keys: 1, bytes: 4_096 } };
  ipc.staying = { versions: 3, unsaved: 2, proposed: 4, calls: 1 } satisfies Staying;
  const said = await asked();

  expect(await screen.findByText(perCount("pluginRemoveVersions", 3))).toBeTruthy();
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.getByText(perCount("pluginRemoveUnsaved", 2))).toBeTruthy();
  expect(screen.getByText(perCount("pluginRemoveProposed", 4))).toBeTruthy();
  expect(screen.getByText(perCount("pluginRemoveCalls", 1))).toBeTruthy();
  expect(screen.getByText(fill("pluginRemoveByHand", weigh(4_096)))).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: t("pluginRemove") }));
  await waitFor(() => expect(said).toEqual([{ everywhere: false }]));
});

it("says how many scripts that other programs run stop with it, and not those that do not run now", async () => {
  ipc.data = holding(0, 0);
  const one = { name: "a.sh", at: null, distro: null, taken: false, allowed: true };
  ipc.scripts = [
    { ...one, state: "ready" },
    { ...one, name: "b.sh", state: "ready", distro: "Ubuntu" },
    { ...one, name: "e.sh", state: "changed" },
    { ...one, name: "c.sh", state: "paused" },
    { ...one, name: "d.sh", state: "ready", allowed: false },
  ];
  await asked();
  expect(await screen.findByText(perCount("pluginRemoveScripts", 2))).toBeTruthy();
});

it("asks apart for the other computers, unticked, when it saved something for them", async () => {
  ipc.data = holding(0, 4_096);
  const said = await asked();

  const box = await screen.findByRole("checkbox", { name: t("pluginRemoveAll") });
  expect((box as HTMLInputElement).checked).toBe(false);
  expect(screen.getByText(fill("pluginRemoveAllWhy", weigh(4_096)))).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: t("pluginRemove") }));
  await waitFor(() => expect(said).toEqual([{ everywhere: false }]));

  await userEvent.click(screen.getByRole("button", { name: "go" }));
  await userEvent.click(await screen.findByRole("checkbox"));
  await userEvent.click(screen.getByRole("button", { name: t("pluginRemove") }));
  await waitFor(() => expect(said[1]).toEqual({ everywhere: true }));

  await userEvent.click(screen.getByRole("button", { name: "go" }));
  await userEvent.click(await screen.findByRole("button", { name: t("cancel") }));
  await waitFor(() => expect(said[2]).toBeNull());
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(sure).toEqual([]);
});

it("asks as before when it saved nothing for them", async () => {
  ipc.data = holding(4_096, 0);
  const said = await asked();
  await waitFor(() => expect(said).toEqual([{ everywhere: false }]));
  expect(sure).toEqual([`${fill("pluginRemoveSure", "Tidy")} ${t("pluginRemoveBack")}`]);
});

it("still removes one whose data cannot be read, and promises only what goes from here", async () => {
  ipc.broken = true;
  const said = await asked();
  await waitFor(() => expect(said).toEqual([{ everywhere: false }]));
  const words = `${fill("pluginRemoveTitle", "Tidy")} ${t("pluginRemoveHere")}`;
  expect(sure).toEqual([`${words} ${t("pluginRemoveBack")}`]);
});
