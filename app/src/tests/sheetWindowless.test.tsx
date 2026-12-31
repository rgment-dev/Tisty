import { render, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { BlockReach } from "../plugins/running/blocks";
import Sheet from "../ui/Sheet";

const page = vi.hoisted(() => ({ reached: [] as BlockReach[] }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: () => Promise.resolve(null),
  convertFileSrc: (path: string) => path,
}));
vi.mock("../ui/Page", () => ({
  default: ({ blocks }: { blocks: BlockReach }) => {
    page.reached.push(blocks);
    return null;
  },
}));

it.each([
  ["offers a window over the blocks of a document", false, true],
  ["offers no window where the document lets none open", true, false],
])("%s", async (_, windowless, offers) => {
  page.reached = [];
  const quiet = { onAside: () => {}, onWrite: () => {} };
  render(<Sheet {...quiet} file="a.md" value="# A" label="A" wholeable windowless={windowless} />);

  await waitFor(() => expect(page.reached.length).toBeGreaterThan(0));
  expect(page.reached.every(({ open }) => Boolean(open) === offers)).toBe(true);
});
