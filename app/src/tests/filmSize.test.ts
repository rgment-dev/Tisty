import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const serve = vi.hoisted(() => vi.fn());
vi.mock("../inUse", () => ({ serve }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (at: string) => `asset:${at}` }));

const { filmSize } = await import("../plugins/filmSize");

let films: HTMLVideoElement[] = [];
const learns = async (wide: number, tall: number) => {
  await vi.waitFor(() => expect(films).toHaveLength(1));
  Object.defineProperties(films[0], { videoWidth: { value: wide }, videoHeight: { value: tall } });
  films[0].dispatchEvent(new Event("loadedmetadata"));
};

beforeEach(() => {
  films = [];
  serve.mockReset().mockImplementation(async (at: string) => `/store/${at}`);
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});
  const make = document.createElement.bind(document);
  vi.spyOn(document, "createElement").mockImplementation((name: string) => {
    const one = make(name);
    if (one instanceof HTMLVideoElement) films.push(one);
    return one;
  });
});
afterEach(() => vi.restoreAllMocks());

describe("the size of a film", () => {
  it("is the one it is seen at, asked for once, and the file is let go of", async () => {
    const asked = filmSize("a.mp4");
    await learns(1080, 1920);
    expect(await asked).toEqual([1080, 1920]);
    expect(films[0].hasAttribute("src")).toBe(false);
    expect(await filmSize("a.mp4")).toEqual([1080, 1920]);
    expect(serve).toHaveBeenCalledOnce();
  });

  it("is none when the window cannot play it", async () => {
    const failing = filmSize("b.ogv");
    await vi.waitFor(() => expect(films).toHaveLength(1));
    films[0].dispatchEvent(new Event("error"));
    expect(await failing).toBeNull();
  });

  it("is 16:9 when it has no picture or cannot be reached, and is asked for again", async () => {
    const blind = filmSize("b.mp4");
    await learns(0, 0);
    expect(await blind).toEqual([1280, 720]);
    serve.mockRejectedValue(new Error("gone"));
    expect(await filmSize("b.mp4")).toEqual([1280, 720]);
    expect(serve).toHaveBeenCalledTimes(2);
  });

  it("is not waited for longer than a moment", async () => {
    const asked = filmSize("c.mp4");
    await vi.waitFor(() => expect(films).toHaveLength(1));
    await vi.advanceTimersByTimeAsync(1_500);
    expect(await asked).toEqual([1280, 720]);
    expect(films[0].hasAttribute("src")).toBe(false);

    serve.mockReturnValue(new Promise(() => {}));
    const lost = filmSize("d.mp4");
    await vi.advanceTimersByTimeAsync(1_500);
    expect(await lost).toEqual([1280, 720]);
  });
});
