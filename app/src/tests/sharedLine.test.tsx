import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { adopt } from "../locales";
import SharedLine from "../ui/SharedLine";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: unknown }[],
  share: null as unknown,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => {
    ipc.calls.push({ cmd, args });
    return Promise.resolve(cmd === "doc_share_card" ? ipc.share : null);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

const SHARE = {
  read: "https://tisty.cl/a#k",
  edit: null,
  version: 1,
  taken: false,
  held: false,
  told: [],
  owner: null,
  signer: null,
  editors: [],
  signsAs: null,
  languages: [],
};

beforeEach(() => {
  adopt("en");
  ipc.calls = [];
  ipc.share = null;
});

const shown = () =>
  render(<SharedLine id="01R" title="Rules" onKeep={() => undefined} onError={vi.fn()} />);

describe("the share of a document said on one line", () => {
  it("says nothing while the document has no share", async () => {
    const { container } = shown();
    await waitFor(() => expect(ipc.calls.map((one) => one.cmd)).toContain("doc_share_card"));
    expect(ipc.calls.find((one) => one.cmd === "doc_share_card")?.args).toEqual({ id: "01R" });
    expect(container.textContent).toBe("");
  });

  it("tells a share that stands, and opens and shuts what it holds", async () => {
    ipc.share = SHARE;
    shown();
    expect(await screen.findByText("Read only")).toBeTruthy();
    expect(screen.queryByText(SHARE.read)).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "See" }));
    expect(screen.getByText(SHARE.read)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Stop sharing" })).toBeTruthy();

    await userEvent.click(screen.getByRole("button", { name: "Hide" }));
    expect(screen.queryByText(SHARE.read)).toBeNull();
  });
});
