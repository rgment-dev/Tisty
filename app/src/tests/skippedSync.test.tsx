import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ended } from "../coming";
import type { Carrying } from "../core";
import { skippedHere } from "../skipped";
import { useOverview } from "../ui/useOverview";

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => Promise.resolve(null) }));

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));

const kept = { said: ["look", "syncBroke"], until: Date.now() + 86_400_000 };

const folder = {
  asked: true,
  mode: "folder",
  chosen: "C:/OneDrive/Tisty",
  clouds: [],
  heard: new Date().toISOString(),
} as unknown as Carrying;

beforeEach(() => skippedHere.put({ sync: kept }));

describe("a skipped folder sync before the first round", () => {
  it("is kept until a round ends well", () => {
    renderHook(() =>
      useOverview({
        state: folder,
        status: null,
        build: null,
        kept: null,
        keys: undefined,
        alias: undefined,
        ready: null,
        audit: null,
        seen: null,
        wired: null,
        skills: null,
        waiting: false,
      }),
    );
    expect(skippedHere.current().sync).toEqual(kept);

    act(() => ended(null));

    expect(skippedHere.current().sync).toBeUndefined();
  });
});
