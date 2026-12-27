import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Glance } from "../citing";
import { mountPlugin } from "../plugins/frame";
import { glancesOver } from "../plugins/frameGlance";
import { glanceDrawn, type Place } from "../plugins/glanceDrawn";
import { aimOf, glanceTicket } from "../plugins/glanceTickets";
import { KEYS_SAID } from "../plugins/keyed";

const invoked = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invoked }));

const SAID: Glance = {
  title: "Viajes",
  heading: "Hoteles",
  html: "<p>El del mar.</p>",
  more: true,
};
const ticket = glanceTicket("tisty:doc/dev_a-0002#hoteles") as string;
const AT: Place = [0.1, 0.2, 0.3];

const framed = () => {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  return frame;
};
const shown = () => document.querySelector<HTMLIFrameElement>('iframe[aria-hidden="true"]');
const later = async (ms = 450) => {
  await vi.advanceTimersByTimeAsync(ms);
  await vi.dynamicImportSettled();
  await vi.advanceTimersByTimeAsync(0);
};
const moved = (on: Element) => on.dispatchEvent(new MouseEvent("mousemove", { bubbles: true }));

beforeEach(() => {
  vi.useFakeTimers();
  invoked.mockReset();
  invoked.mockResolvedValue(SAID);
});

afterEach(() => {
  vi.useRealTimers();
  document.body.replaceChildren();
});

describe("the ticket a page is given for a cited document", () => {
  it("is the same for the same link and leads back to the document and its heading", () => {
    expect(glanceTicket("tisty:doc/dev_a-0002#hoteles")).toBe(ticket);
    expect(aimOf(ticket)).toEqual({ file: "dev_a-0002", heading: "hoteles" });
    expect(glanceTicket("tisty:doc/dev_a-0002")).not.toBe(ticket);
  });

  it("is given for no other kind of address", () => {
    for (const to of ["https://a.org", "tisty:task/01ARZ", "attachments/a.png", "tisty:doc/", ""]) {
      expect(glanceTicket(to), to).toBeNull();
    }
  });
});

describe("a glance over a plugin's frame", () => {
  const watched = () => {
    const frame = framed();
    const look = vi.fn(() => Promise.resolve(SAID));
    return { frame, look, ...glancesOver(frame, look) };
  };

  it("opens only once the pointer has rested on the link for a while", async () => {
    const { look, rests } = watched();
    rests([ticket, ...AT]);
    await later(449);
    expect(look).not.toHaveBeenCalled();
    expect(shown()).toBeNull();
    await later(1);
    expect(look).toHaveBeenCalledExactlyOnceWith("dev_a-0002", "hoteles");
    expect(shown()).not.toBeNull();
  });

  it.each([
    ["a ticket made up", ["made-up", ...AT]],
    ["a ticket that is no words", [7, ...AT]],
    ["a place in words", [ticket, "0.1", 0.2, 0.3]],
    ["a place that is no number", [ticket, 0.1, Number.NaN, 0.3]],
    ["a place far from the frame", [ticket, 0.1, 0.2, 9]],
    ["half a place", [ticket, 0.1]],
    ["nothing", []],
  ])("opens nothing for %s", async (_what, said) => {
    const { look, rests } = watched();
    rests(said);
    await later();
    expect(look).not.toHaveBeenCalled();
    expect(shown()).toBeNull();
  });

  it("shuts when the page says the pointer left the link", async () => {
    const { rests } = watched();
    rests([ticket, ...AT]);
    await later();
    rests([]);
    expect(shown()).toBeNull();
  });

  it("shuts when the pointer moves in the window outside the frame, and not over it", async () => {
    const { frame, rests } = watched();
    rests([ticket, ...AT]);
    await later();
    moved(frame);
    expect(shown()).not.toBeNull();
    moved(document.body);
    expect(shown()).toBeNull();
  });

  it("never opens if the pointer is gone before the while is up", async () => {
    const { look, rests } = watched();
    rests([ticket, ...AT]);
    moved(document.body);
    await later();
    expect(look).not.toHaveBeenCalled();
  });

  it("paints nothing with an answer that comes after it was shut", async () => {
    const { look, rests, shut } = watched();
    let answer: (said: Glance) => void = () => {};
    look.mockReturnValue(new Promise<Glance>((done) => (answer = done)));
    rests([ticket, ...AT]);
    await later();
    shut();
    answer(SAID);
    await later(0);
    expect(shown()).toBeNull();
  });

  it("paints nothing over a frame that is gone, nor when the look fails", async () => {
    const { frame, look, rests } = watched();
    look.mockRejectedValueOnce(new Error("gone"));
    rests([ticket, ...AT]);
    await later();
    expect(shown()).toBeNull();
    rests([ticket, ...AT]);
    frame.remove();
    await later();
    expect(shown()).toBeNull();
  });

  it("is told by the page of a mounted plugin, and goes when the plugin is stopped", async () => {
    const into = document.createElement("div");
    document.body.append(into);
    const mounted = mountPlugin(
      into,
      { id: "abc", page: "view" },
      { methods: {}, grants: new Map() },
    );
    const port = {
      postMessage: vi.fn(),
      close: vi.fn(),
      onmessage: null as ((event: { data: unknown }) => void) | null,
    };
    const hello = new MessageEvent("message", { data: KEYS_SAID, origin: "null" });
    Object.defineProperties(hello, {
      source: { value: mounted.frame.contentWindow },
      ports: { value: [port] },
    });
    window.dispatchEvent(hello);

    port.onmessage?.({ data: ["glance", ticket, ...AT] });
    await later();
    expect(shown()).not.toBeNull();
    mounted.stop();
    expect(shown()).toBeNull();
  });
});

describe("the box drawn over the frame", () => {
  const sized = (frame: HTMLIFrameElement, at: { left: number; top: number }) => {
    vi.spyOn(frame, "getBoundingClientRect").mockReturnValue({
      ...at,
      width: 400,
      height: 200,
    } as DOMRect);
    vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1000);
    vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(600);
  };
  const drawn = (frame: HTMLIFrameElement, tall: number, place: Place, said = SAID) => {
    const held = glanceDrawn(frame, said, place);
    const inner = held.contentDocument as Document;
    inner.open();
    inner.write(held.srcdoc);
    inner.close();
    const box = inner.querySelector<HTMLElement>(".glance") as HTMLElement;
    Object.defineProperty(box, "offsetHeight", { value: tall, configurable: true });
    held.dispatchEvent(new Event("load"));
    return { held, inner };
  };

  afterEach(() => vi.restoreAllMocks());

  it("takes no press, no focus and runs nothing", () => {
    const frame = framed();
    const held = glanceDrawn(frame, { ...SAID, html: "<script>parent.ran = true</script>" }, AT);
    expect(held.getAttribute("sandbox")).toBe("allow-same-origin");
    expect(held.style.pointerEvents).toBe("none");
    expect(held.tabIndex).toBe(-1);
    expect(held.referrerPolicy).toBe("no-referrer");
    expect(held.style.visibility).toBe("hidden");
  });

  it("opens under the link where there is room", () => {
    const frame = framed();
    sized(frame, { left: 100, top: 100 });
    const { held, inner } = drawn(frame, 120, [0.25, 0.2, 0.3]);
    expect(held.style.visibility).toBe("visible");
    // Under the link: 100 + 0.3 * 200 + 6, less the 24 kept round the box.
    expect(held.style.top).toBe("142px");
    expect(held.style.left).toBe("176px");
    expect(inner.querySelector(".glance-title")?.textContent).toBe("Viajes › Hoteles");
  });

  it("opens over the link where it does not fit under, and never past the window's edges", () => {
    const frame = framed();
    sized(frame, { left: 700, top: 400 });
    const { held } = drawn(frame, 180, [0.9, 0.7, 0.8]);
    expect(held.style.top).toBe(`${400 + 140 - 180 - 6 - 24}px`);
    expect(held.style.left).toBe(`${1000 - 360 - 12 - 24}px`);
  });

  it("keeps a margin from the top when it fits neither way", () => {
    const frame = framed();
    sized(frame, { left: 0, top: 0 });
    const { held } = drawn(frame, 590, [0, 0.4, 0.5]);
    expect(held.style.top).toBe(`${12 - 24}px`);
    expect(held.style.left).toBe(`${12 - 24}px`);
  });
});
