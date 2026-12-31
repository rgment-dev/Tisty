import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Filed } from "../core";
import { setOpen } from "../plugins/kept/opened";
import Folder from "../ui/Folder";
import { openCarriers } from "./carriedOpen";

const paper = (id: string, title: string, more: Partial<Filed> = {}): Filed => ({
  id,
  file: `a3f1-${id}`,
  title,
  folder: null,
  archived: false,
  away: false,
  ...more,
});

const docs = [
  paper("1", "Suelto"),
  paper("2", "Ideas"),
  paper("3", "Diario 2026", { diary: true }),
];

const show = () =>
  render(
    <Folder
      folder={null}
      folders={[]}
      docs={docs}
      pinned="a3f1-2"
      onOpen={vi.fn()}
      onHere={vi.fn()}
    />,
  );
const listed = (name: string) => screen.queryByRole("button", { name: new RegExp(name) });

afterEach(() => setOpen(null));

describe("the Ideas sheet and a diary book at the root of the folder view", () => {
  it("are loose documents while no plugin draws them", () => {
    setOpen([]);
    show();

    expect(listed("Suelto")).toBeTruthy();
    expect(listed("Ideas")).toBeTruthy();
    expect(listed("Diario 2026")).toBeTruthy();
  });

  it.each([
    ["the plugins are still opening", () => setOpen(null)],
    ["a plugin draws them", () => openCarriers()],
  ])("are not listed while %s", (_, set) => {
    set();
    show();

    expect(listed("Suelto")).toBeTruthy();
    expect(listed("Ideas")).toBeNull();
    expect(listed("Diario 2026")).toBeNull();
  });
});
