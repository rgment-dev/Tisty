import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { useAgentsWork } from "../plugins/agentsWork";
import { setOpen } from "../plugins/host";
import { tellWent } from "../plugins/went";

beforeEach(() => setOpen(null));
afterEach(() => {
  tellWent([]);
  setOpen(null);
});

describe("what agents does", () => {
  it("goes on by Tisty where its plugin cannot run, stopped or waits for an answer", () => {
    const { result } = renderHook(useAgentsWork);
    act(() => setOpen([]));
    expect(result.current).toBe(true);
  });

  it("goes with its plugin once the person turned it off, and only then", () => {
    const { result } = renderHook(useAgentsWork);
    act(() => {
      tellWent(["agents"]);
      setOpen([]);
    });
    expect(result.current).toBe(false);

    act(() => tellWent(["brainsty", "diary", "ideas"]));
    expect(result.current).toBe(true);
  });
});
