import { beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../plugins/kept/served", async (real) => ({
  ...(await real<typeof import("../plugins/kept/served")>()),
  DOORS: (await import("../plugins/kept/apiNext")).DOORS,
}));

import { pluginCall } from "../api/plugins";
import { adopt } from "../locales";
import { fileDrawn } from "../plugins/calls/blocks/pictured";
import { FILES_READ, files } from "../plugins/calls/files/files";
import { changedSaid, mediaSaid, sizeSaid } from "../plugins/calls/files/filesSaid";
import { callFinished } from "../plugins/door/methods";
import { handOf } from "../plugins/kept/gesture";
import { SENT_WITHIN_MS } from "../plugins/kept/shown";
import type { FileCard } from "../plugins/kept/types";

const call = vi.mocked(pluginCall);
const plugin = { id: "acme", name: "Acme", granted: ["files.read"] } as unknown as OpenPlugin;

beforeEach(() => {
  adopt("en");
  call.mockReset();
});

describe("the files a plugin lists", () => {
  it("say their size, their date and their type to the person", async () => {
    const one = { of: { place: "notes", file: "trip.ics" }, name: "trip.ics" };
    const told = { ...one, media: "text/calendar", bytes: 48_211, changedAt: null };
    call.mockResolvedValue({ items: [told], next: null });
    const { items } = (await callFinished("acme", "files.list", {})) as { items: FileCard[] };
    expect(items).toEqual([
      { ...told, mediaSaid: "ICS text", sizeSaid: "48 kB", changedSaid: null },
    ]);
  });

  it("say a size in the unit that fits", () => {
    expect([0, 1, 999, 1_000, 1_540_000, 999_999].map(sizeSaid)).toEqual([
      "0 bytes",
      "1 byte",
      "999 bytes",
      "1 kB",
      "1.5 MB",
      "1 MB",
    ]);
  });

  it("say the year of a day that is not of this one", () => {
    const now = new Date(2026, 11, 29, 12);
    const iso = (...at: [number, number, number, number]) => new Date(...at).toISOString();
    expect(changedSaid(iso(2026, 11, 29, 9), now)).toMatch(/^today 0?9:00\sAM$/);
    expect(changedSaid(iso(2026, 2, 3, 9), now)).not.toContain("2026");
    const old = iso(2019, 2, 3, 9).replace("000Z", "123456789Z");
    expect(changedSaid(old, now)).toContain("March 3, 2019");
  });

  it("say a type in the language of the person", () => {
    adopt("es");
    expect(mediaSaid("map.png", "image/png")).toBe("Imagen PNG");
    expect(mediaSaid("LICENSE", "application/octet-stream")).toBe("Archivo");
  });
});

describe("a file a plugin reads", () => {
  const read = files(fileDrawn)(
    plugin,
    handOf(() => false),
    () => true,
  )[FILES_READ];

  it("needs no press, and may be as long as a talk of many megabytes", async () => {
    const said = { content: { form: "text", text: "hello" }, veiled: 0 };
    call.mockResolvedValue(said);
    expect(await read.run({ of: { place: "notes" }, form: "text" })).toEqual(said);
    expect(read.within).toBe(600_000);
    expect(read.longestAnswer).toBeGreaterThan(30_000_000);
    expect(read).toMatchObject({
      waits: true,
      permission: "files.pick",
      beside: ["files.attached", "files.read", "files.attached-content"],
    });
  });

  it("says which page reads it, and is waited for while the person is asked about a password in it", async () => {
    vi.useFakeTimers();
    const page = () => call.mock.lastCall?.[5];
    const held = vi.fn(async (asked: Promise<unknown>) => asked);
    const said = { content: { form: "text", text: "hello" }, veiled: 1 };
    let answer: (said: unknown) => void = () => undefined;
    call.mockImplementation(() => new Promise((done) => (answer = done)));
    const passes = files(fileDrawn)(
      { ...plugin, granted: ["files.read", "secrets.pass"] },
      handOf(() => false),
      () => true,
    )[FILES_READ];
    expect(passes).toMatchObject({ patient: true });
    const asked = { of: { place: "notes" }, form: "text" };
    const alone = read.run(asked, undefined, held as never);
    await vi.advanceTimersByTimeAsync(SENT_WITHIN_MS);
    expect(held).not.toHaveBeenCalled();
    answer(said);
    await alone;
    const reading = passes.run(asked, undefined, held as never);
    await vi.advanceTimersByTimeAsync(SENT_WITHIN_MS);
    expect(held).toHaveBeenCalledOnce();
    answer(said);
    expect(await reading).toEqual(said);
    vi.useRealTimers();

    call.mockReset().mockResolvedValue(said);
    await read.run({ of: { place: "notes" }, form: "text" });
    const mine = page();
    await read.run({ of: { place: "notes" }, form: "text" });
    expect(page()).toBe(mine);
    const another = files(fileDrawn)(
      plugin,
      handOf(() => false),
      () => true,
    )[FILES_READ];
    await another.run({ of: { place: "notes" }, form: "text" });
    expect(page()).toBeTruthy();
    expect(page()).not.toBe(mine);
  });
});
