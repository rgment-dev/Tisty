import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { useEffect } from "react";
import type { Head } from "tisty-editor/read";
import { afterEach, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Filed } from "../core";
import { t } from "../locales";
import { setOpen } from "../plugins/host";
import Docs from "../ui/Docs";

const ipc = vi.hoisted(() => ({ writes: [] as string[], drawn: true }));

const one: Filed = {
  id: "id-one",
  file: "one",
  title: "one",
  folder: null,
  archived: false,
  away: false,
};

vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => ({ papersChanged: () => {} }),
  useDeskActs: () => ({ papersChanged: () => {} }),
}));
const two: Filed = { ...one, id: "id-two", file: "two", title: "two" };

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./opened")).opening((cmd: string) => {
    if (cmd === "doc_write" || cmd === "doc_save") ipc.writes.push(cmd);
    if (cmd === "doc_versions") return Promise.resolve({ versions: [], kept: 0 });
    if (cmd === "plugin_sheet" && !ipc.drawn) return Promise.resolve(null);
    if (cmd === "plugin_sheet")
      return Promise.resolve({
        plugin: "scribe",
        layout: "own",
        kind: "scribe/note",
        entry: "p.html",
        sheet: { doc: "one", title: "one", writable: true },
      });
    return Promise.resolve(cmd === "doc_read" ? "The words of always." : null);
  }),
}));
vi.mock("../ui/Sheet", () => ({
  default: ({ value, onOutline }: { value: string; onOutline?: (heads: Head[]) => void }) => {
    useEffect(
      () => onOutline?.([{ key: "0", level: 1, text: "Of before", go: () => {} }]),
      [onOutline],
    );
    return <output aria-label="editor">{value}</output>;
  },
}));
vi.mock("../plugins/PluginSheet", async (real) => ({
  ...(await real<typeof import("../plugins/PluginSheet")>()),
  default: () => <output aria-label="sheet" />,
}));

const scribe = (panel?: "shown" | "hidden"): OpenPlugin => ({
  id: "scribe",
  name: "Scribe",
  provenance: "listed",
  granted: ["ui.sheets"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    sheets: [{ kind: "scribe/note", entry: "p.html", layout: "own", panel }],
  },
});

const turning = () =>
  screen.queryByRole("button", { name: new RegExp(`${t("asideShow")}|${t("asideHide")}`) });
const drawn = async (panel?: "shown" | "hidden") => {
  setOpen([scribe(panel)]);
  render(<Docs open="one" known={[one]} onKept={() => {}} onError={() => {}} />);
  await screen.findByLabelText("sheet");
};

afterEach(() => {
  cleanup();
  setOpen(null);
  ipc.writes = [];
  ipc.drawn = true;
});

it("keeps the panel at the right away from a sheet that does not ask for it", async () => {
  await drawn();
  expect(turning()).toBeNull();
});

it("gives the panel to a sheet that asks for it, with nothing that lays its words out", async () => {
  await drawn("shown");
  const button = turning();
  expect(button).toBeTruthy();
  if (screen.queryByRole("button", { name: t("asideShow") })) act(() => button?.click());
  expect(await screen.findByRole("button", { name: t("asideHide") })).toBeTruthy();
  expect(screen.queryByText(t("sideColor"))).toBeNull();
  expect(ipc.writes).toEqual([]);
});

it("gives the panel back once the person sees the document as Markdown", async () => {
  await drawn();
  act(() => screen.getByRole("button", { name: t("pluginSheetPlain") }).click());
  await screen.findByLabelText("editor");
  expect(turning()).toBeTruthy();
});

it("shows in the panel nothing of the outline of the document that was open before", async () => {
  setOpen([scribe("shown")]);
  ipc.drawn = false;
  const docs = (open: string) => (
    <Docs open={open} known={[one, two]} onKept={() => {}} onError={() => {}} />
  );
  const { rerender } = render(docs("two"));
  await screen.findByLabelText("editor");
  if (screen.queryByRole("button", { name: t("asideShow") })) act(() => turning()?.click());
  expect(await screen.findByRole("button", { name: "Of before" })).toBeTruthy();
  ipc.drawn = true;
  rerender(docs("one"));
  await screen.findByLabelText("sheet");
  expect(screen.getByRole("button", { name: t("asideHide") })).toBeTruthy();
  await waitFor(() => expect(screen.queryByRole("button", { name: "Of before" })).toBeNull());
});
