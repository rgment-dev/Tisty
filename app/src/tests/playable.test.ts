import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const serve = vi.hoisted(() => vi.fn());
const keptHere = vi.hoisted(() => vi.fn());
vi.mock("../inUse", () => ({ serve }));
vi.mock("../api/attachments", () => ({ keptHere }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (at: string) => `asset:${at}` }));

const { playable } = await import("../plugins/calls/documents/playable");

let films: HTMLVideoElement[] = [];
const learns = async (wide: number, tall: number) => {
  await vi.waitFor(() => expect(films).toHaveLength(1));
  Object.defineProperties(films[0], { videoWidth: { value: wide }, videoHeight: { value: tall } });
  films[0].dispatchEvent(new Event("loadedmetadata"));
};

beforeEach(() => {
  films = [];
  serve.mockReset().mockImplementation(async (at: string) => `/store/${at}`);
  keptHere.mockReset().mockResolvedValue(true);
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});
  const make = document.createElement.bind(document);
  vi.spyOn(document, "createElement").mockImplementation((name: string) => {
    const one = make(name);
    if (one instanceof HTMLVideoElement) films.push(one);
    return one;
  });
});
afterEach(() => vi.restoreAllMocks());

describe("whether a file plays, and its size", () => {
  it("is the one it is seen at, asked for once, and the file is let go of", async () => {
    const asked = playable("a.mp4");
    await learns(1080, 1920);
    expect(await asked).toEqual([1080, 1920]);
    expect(films[0].hasAttribute("src")).toBe(false);
    expect(await playable("a.mp4")).toEqual([1080, 1920]);
    expect(serve).toHaveBeenCalledOnce();
  });

  it("is none when the window cannot play it", async () => {
    const failing = playable("b.ogv");
    await vi.waitFor(() => expect(films).toHaveLength(1));
    films[0].dispatchEvent(new Event("error"));
    expect(await failing).toBeNull();
  });

  it("is 16:9 for a sound, asked for once", async () => {
    const sound = playable("b.mp3");
    await learns(0, 0);
    expect(await sound).toEqual([1280, 720]);
    expect(await playable("b.mp3")).toEqual([1280, 720]);
    expect(serve).toHaveBeenCalledOnce();
  });

  it("is none, and nothing is asked for, when the file is only in the cloud", async () => {
    keptHere.mockResolvedValue(false);
    expect(await playable("e.mp4")).toBeNull();
    expect(serve).not.toHaveBeenCalled();
    expect(films).toHaveLength(0);
  });

  it("is none when the file cannot be reached", async () => {
    serve.mockRejectedValue(new Error("gone"));
    expect(await playable("f.mp4")).toBeNull();
  });

  it("is not waited for longer than a moment", async () => {
    const asked = playable("c.mp4");
    await vi.waitFor(() => expect(films).toHaveLength(1));
    await vi.advanceTimersByTimeAsync(1_500);
    expect(await asked).toEqual([1280, 720]);
    expect(films[0].hasAttribute("src")).toBe(false);

    serve.mockReturnValue(new Promise(() => {}));
    const lost = playable("d.mp4");
    await vi.advanceTimersByTimeAsync(1_500);
    expect(await lost).toEqual([1280, 720]);
  });
});
