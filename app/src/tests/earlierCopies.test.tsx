import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Earlier as Version } from "../earlier";
import { t } from "../locales";
import { cut } from "../saving";
import { asksSure } from "../sure";
import Earlier from "../ui/Earlier";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  versions: [] as unknown[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown> = {}) => {
    ipc.calls.push({ cmd, args });
    switch (cmd) {
      case "doc_versions":
        return Promise.resolve({ versions: ipc.versions, kept: ipc.versions.length });
      case "doc_version":
        return Promise.resolve(`# Rules\n\nversion ${String(args.print)[0]}`);
      case "doc_history_empty":
        return Promise.resolve(1);
      default:
        return Promise.resolve(null);
    }
  },
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));

vi.mock("../ui/Page", () => ({
  default: ({ body }: { body: string }) => <article aria-label="drawn by the core">{body}</article>,
}));

const older: Version = {
  print: "a".repeat(64),
  wrote: "2026-11-10T10:40:00Z",
  replaced: "2026-11-11T09:00:00Z",
  by: "mac-1",
  bytes: 3200,
  here: true,
};
const newer: Version = {
  print: "b".repeat(64),
  wrote: "2026-11-12T08:15:00Z",
  replaced: "2026-11-12T18:00:00Z",
  by: "mac-1",
  bytes: 4100,
  here: true,
};

const called = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const list = () => screen.getByRole("list", { name: t("earlierList") });

const view = () => {
  const hands = { onClose: vi.fn(), onError: vi.fn(), onBack: vi.fn(() => Promise.resolve()) };
  render(<Earlier doc="d-1" title="Rules" {...hands} />);
  return hands;
};

beforeEach(() => {
  cut("d-1");
  ipc.calls = [];
  ipc.versions = [];
  asksSure(null);
});

describe("the versions window of a document, an agent's as any other", () => {
  it("asks for the versions alone", async () => {
    ipc.versions = [newer, older];
    view();
    expect(await within(list()).findAllByRole("listitem")).toHaveLength(2);
    expect(called("doc_versions")).toHaveLength(1);
  });

  it("says there is no version yet", async () => {
    view();
    expect(await screen.findByText(t("earlierNone"))).toBeTruthy();
  });

  it("asks the plain emptying question", async () => {
    ipc.versions = [newer];
    const asked: string[] = [];
    asksSure((words: string) => {
      asked.push(words);
      return Promise.resolve(true);
    });
    view();
    await screen.findByText(/version b/);
    await userEvent.click(screen.getByRole("button", { name: t("earlierEmpty") }));
    await waitFor(() => expect(called("doc_history_empty")).toHaveLength(1));
    expect(asked).toEqual([t("earlierEmptySure")]);
  });
});
