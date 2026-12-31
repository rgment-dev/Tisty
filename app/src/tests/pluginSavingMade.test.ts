import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("../api/plugins", () => ({ pluginSave: vi.fn(), pluginSaveMade: vi.fn() }));

import type { OpenPlugin } from "../api/pluginOpened";
import { pluginSave, pluginSaveMade } from "../api/plugins";
import { handOf } from "../plugins/kept/gesture";
import { setOpen } from "../plugins/kept/opened";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { SAVE_METHOD, saves } from "../plugins/saving";

const window = vi.mocked(pluginSave);
const judged = vi.mocked(pluginSaveMade);

const NS = 'xmlns="http://www.w3.org/2000/svg"';
const HOSTILE = `<svg ${NS} width="10" height="10" onload="x()"><script>x()</script><rect width="1"/></svg>`;
const PAINTED = [137, 80, 78, 71];
const ONLY_BYTES = ["gif", "webp", "zip"];

const base64 = (bytes: Iterable<number>) => btoa(String.fromCharCode(...bytes));
const utf8 = (text: string) => base64(new TextEncoder().encode(text));

class Picture {
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  naturalWidth = 10;
  naturalHeight = 10;
  set src(_: string) {
    queueMicrotask(() => this.onload?.());
  }
}

const open = (speaksNext: boolean) =>
  setOpen([{ id: "my-plugin", name: "Mine", granted: [], speaksNext } as unknown as OpenPlugin]);

beforeEach(() => {
  open(true);
  window.mockReset().mockResolvedValue({ answer: "done" });
  judged.mockReset().mockResolvedValue({ answer: "done" });
  vi.stubGlobal("Image", Picture);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    fillRect: () => {},
    drawImage: () => {},
  } as never);
  vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation(((
    done: (blob: Blob) => void,
  ) => done({ arrayBuffer: async () => new Uint8Array(PAINTED).buffer } as Blob)) as never);
});

afterEach(() => {
  setOpen(null);
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const pressed = handOf(() => true);

const run = (args: unknown, hand = pressed, named = () => "Doc") =>
  saves("my-plugin", () => true, hand, named)[SAVE_METHOD].run(args);

const refused = async (promise: Promise<unknown>) => {
  const error = (await promise.catch((one) => one)) as BridgeRefusal;
  expect(error).toBeInstanceOf(BridgeRefusal);
  return error;
};

const nothingAsked = () => {
  expect(window).not.toHaveBeenCalled();
  expect(judged).not.toHaveBeenCalled();
};

const TABLE = { sheets: [{ name: "A", rows: [["=1", 2, null]] }] };

describe("saving for a plugin made for the first minor", () => {
  beforeEach(() => open(false));

  it.each([
    { kind: "json", text: "{}" },
    { kind: "zip", bytes: "UEs=" },
    { kind: "png", bytes: "iVBORw==" },
    { kind: "xlsx", table: TABLE },
  ])("refuses what came later: %o", async (args) => {
    expect((await refused(run({ name: "a", ...args }))).code).toBe("invalid");
    nothingAsked();
  });

  it("still saves the words it always could", async () => {
    await run({ kind: "md", name: "a", text: "hi" });
    expect(window).toHaveBeenCalledOnce();
  });
});

describe("saving a table", () => {
  it("hands it over for Tisty to write", async () => {
    await run({ kind: "xlsx", name: "a", table: TABLE });
    const table = JSON.stringify(TABLE);
    expect(judged).toHaveBeenCalledWith("my-plugin", "a", "xlsx", { table });
    expect(window).not.toHaveBeenCalled();
  });

  const round: { self?: unknown } = {};
  round.self = round;
  it.each<readonly [string, unknown]>([
    ["a workbook already written", { kind: "xlsx", bytes: "eA==" }],
    ["a workbook as text", { kind: "xlsx", text: "x" }],
    ["a table for another kind", { kind: "csv", table: TABLE }],
    ["a table and bytes", { kind: "xlsx", table: TABLE, bytes: "eA==" }],
    ["a number that is none", { kind: "xlsx", table: { sheets: [{ rows: [[Number.NaN]] }] } }],
    ["a table that holds itself", { kind: "xlsx", table: round }],
  ])("refuses %s as invalid", async (_, args) => {
    expect((await refused(run(args))).code).toBe("invalid");
    nothingAsked();
  });

  it("refuses one too long as too big", async () => {
    const table = { sheets: [{ name: "A", rows: [["a".repeat(900_000)]] }] };
    expect((await refused(run({ kind: "xlsx", table }))).code).toBe("too-big");
    nothingAsked();
  });

  it("says where it is not well said", async () => {
    judged.mockRejectedValue({ code: "invalid", name: "table.sheets[0].rows[3][1]" });
    const error = await refused(run({ kind: "xlsx", table: TABLE }));
    expect(error.code).toBe("invalid");
    expect(error.data).toEqual({ field: "table.sheets[0].rows[3][1]" });
  });
});

describe("saving a file the plugin made", () => {
  it.each<readonly [string, unknown]>([
    ["both text and bytes", { kind: "txt", text: "x", bytes: "eA==" }],
    ["neither text nor bytes", { kind: "txt" }],
    ["bytes that are not a string", { kind: "zip", bytes: [80, 75] }],
    ["text that is not a string", { kind: "json", text: {} }],
    ["a kind of no file it knows", { kind: "exe", bytes: "eA==" }],
    ["a name too long", { kind: "zip", bytes: "eA==", name: "a".repeat(201) }],
    ...ONLY_BYTES.map((kind) => [`${kind} given as text`, { kind, text: "x" }] as const),
  ])("refuses %s as invalid", async (_, args) => {
    expect((await refused(run(args))).code).toBe("invalid");
    nothingAsked();
  });

  it.each(["text", "bytes"])("refuses %s over 900000 characters as too big", async (field) => {
    const args = { kind: field === "text" ? "html" : "zip", [field]: "A".repeat(900_001) };
    expect((await refused(run(args))).code).toBe("too-big");
    nothingAsked();
  });

  it.each(["json", "ics", "opml", "html"])("hands %s text over untouched", async (kind) => {
    const text = "<p onclick='x()'>á</p>\n";
    await expect(run({ kind, name: "a", text })).resolves.toEqual({ answer: "done" });
    expect(judged).toHaveBeenCalledWith("my-plugin", "a", kind, { text });
    expect(window).not.toHaveBeenCalled();
  });

  it.each([...ONLY_BYTES, "png", "jpg", "csv", "txt", "md", "json", "ics", "opml", "html"])(
    "hands %s bytes over untouched",
    async (kind) => {
      const bytes = base64([0, 255, 80, 75]);
      await run({ kind, bytes });
      expect(judged).toHaveBeenCalledWith("my-plugin", "Doc", kind, { bytes });
      expect(window).not.toHaveBeenCalled();
    },
  );

  it.each(["png", "jpg"])("paints a %s given as text", async (kind) => {
    await run({ kind, name: "a", text: `<svg ${NS} width="10" height="10"/>` });
    expect(window).toHaveBeenCalledWith("my-plugin", "a", kind, PAINTED);
    expect(judged).not.toHaveBeenCalled();
  });

  it.each(["csv", "txt", "md"])("turns %s text into its bytes itself", async (kind) => {
    await run({ kind, name: "a", text: "á" });
    expect(window).toHaveBeenCalledWith("my-plugin", "a", kind, [195, 161]);
    expect(judged).not.toHaveBeenCalled();
  });

  it.each([
    ["text", { text: HOSTILE }],
    ["bytes", { bytes: utf8(HOSTILE) }],
  ])("cleans an svg that comes as %s", async (_, content) => {
    await run({ kind: "svg", name: "a", ...content });
    const said = new TextDecoder().decode(Uint8Array.from(window.mock.calls[0][3]));
    expect(said).toContain("<rect");
    expect(said).not.toMatch(/script|onload/);
    expect(judged).not.toHaveBeenCalled();
  });

  it.each([
    ["not UTF-8", base64([0x3c, 0x73, 0x76, 0x67, 0xff, 0xfe])],
    ["not base64", "%%%"],
  ])("refuses an svg whose bytes are %s", async (_, bytes) => {
    expect((await refused(run({ kind: "svg", bytes }))).code).toBe("invalid");
    nothingAsked();
  });

  it("drops half a character from the name", async () => {
    await run({ kind: "zip", name: "ab\ud83d", bytes: "eA==" });
    expect(judged.mock.calls[0][1]).toBe("ab");
  });

  it("claims the hand before anything is made or named", async () => {
    const named = vi.fn(() => "Doc");
    const spent = handOf(() => false);
    const error = await refused(run({ kind: "svg", bytes: "%%%" }, spent, named));
    expect(error.code).toBe("denied");
    expect(named).not.toHaveBeenCalled();
    nothingAsked();
  });

  it.each([
    [{ code: "saveOtherKind", name: "zip" }],
    [{ code: "saveRuns" }],
    [{ code: "saveHolds", name: "run.exe" }],
    [{ code: "saveBrings", name: "https://example.com/a.png" }],
  ])("says why a file was not fit: %j", async (reason) => {
    judged.mockRejectedValue(reason);
    const error = await refused(run({ kind: "zip", bytes: "eA==" }));
    expect(error.code).toBe("unfit");
    expect(error.reason).toStrictEqual(reason);
  });

  it.each([
    ["too-big", "too-big"],
    ["invalid", "invalid"],
    ["busy", "busy"],
    ["stopped", "stopped"],
    ["unwritable", "failed"],
  ])("answers %s as %s", async (code, said) => {
    judged.mockRejectedValue({ code });
    const error = await refused(run({ kind: "zip", bytes: "eA==" }));
    expect(error.code).toBe(said);
    expect(error.reason).toBeUndefined();
  });
});
