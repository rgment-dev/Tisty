import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Glance } from "../citing";
import { aimOf, glanceTicket, ticketsKept } from "../plugins/kept/glanceTickets";
import { mountPlugin } from "../plugins/running/frame";
import { glancesOver } from "../plugins/running/frameGlance";
import { KEYS_SAID } from "../plugins/running/keyed";
import { glanceDrawn, type Place } from "../ui/glanceDrawn";

const invoked = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invoked }));

const SAID: Glance = {
  title: "Viajes",
  heading: "Hoteles",
  html: "<p>El del mar.</p>",
  more: true,
};
const DAY = "dev_a-0001";
const ticket = glanceTicket("abc", DAY, "tisty:doc/dev_a-0002#hoteles") as string;
const AT: Place = [0.1, 0.2, 0.3];

const framed = () => {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  return frame;
};
const shown = () => document.querySelector<HTMLIFrameElement>('[aria-hidden="true"] > iframe');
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
    expect(glanceTicket("abc", DAY, "tisty:doc/dev_a-0002#hoteles")).toBe(ticket);
    expect(aimOf("abc", ticket)).toEqual({
      file: "dev_a-0002",
      heading: "hoteles",
      from: DAY,
      to: "tisty:doc/dev_a-0002#hoteles",
    });
    expect(glanceTicket("abc", DAY, "tisty:doc/dev_a-0002")).not.toBe(ticket);
    expect(glanceTicket("abc", "dev_a-0003", "tisty:doc/dev_a-0002#hoteles")).not.toBe(ticket);
  });

  it("is given for no other kind of address", () => {
    for (const to of ["https://a.org", "tisty:task/01ARZ", "attachments/a.png", "tisty:doc/", ""]) {
      expect(glanceTicket("abc", DAY, to), to).toBeNull();
    }
  });
});

describe("whose a ticket is", () => {
  it("leads nowhere for another plugin, and for its own once it is closed", () => {
    const held = glanceTicket("other", DAY, "tisty:doc/dev_a-0002") as string;
    expect(aimOf("abc", held)).toBeUndefined();
    ticketsKept(new Set(["abc"]));
    expect(aimOf("other", held)).toBeUndefined();
    expect(aimOf("abc", ticket)).toBeDefined();
    expect(glanceTicket("other", DAY, "tisty:doc/dev_a-0002")).not.toBe(held);
  });
});

describe("a glance over a plugin's frame", () => {
  const watched = () => {
    const frame = framed();
    const look = vi.fn(() => Promise.resolve(SAID));
    return { frame, look, ...glancesOver(frame, "abc", look) };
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

  it("asks each time whether the document still cites it, and shows nothing when it does not", async () => {
    const { look, rests } = watched();
    invoked.mockRejectedValue("missing");
    rests([ticket, ...AT]);
    await later();
    expect(invoked).toHaveBeenCalledExactlyOnceWith("plugin_cites", {
      id: "abc",
      doc: DAY,
      to: "tisty:doc/dev_a-0002#hoteles",
    });
    expect(look).not.toHaveBeenCalled();
    expect(shown()).toBeNull();
  });

  it.each([
    ["a ticket made up", ["made-up", ...AT]],
    ["a ticket that is no words", [7, ...AT]],
    ["a place in words", [ticket, "0.1", 0.2, 0.3]],
    ["a place that is no number", [ticket, 0.1, Number.NaN, 0.3]],
    ["half a place", [ticket, 0.1]],
    ["nothing", []],
  ])("opens nothing for %s", async (_what, said) => {
    const { look, rests } = watched();
    rests(said);
    await later();
    expect(look).not.toHaveBeenCalled();
    expect(shown()).toBeNull();
  });

  it("stays a moment once the pointer left the link, and then shuts", async () => {
    const { rests } = watched();
    rests([ticket, ...AT]);
    await later();
    rests([]);
    await later(199);
    expect(shown()).not.toBeNull();
    await later(1);
    expect(shown()).toBeNull();
  });

  it("is still there for a pointer that slipped off and came back", async () => {
    const { look, rests } = watched();
    rests([ticket, ...AT]);
    await later();
    const first = shown();
    rests([]);
    await later(150);
    rests([ticket, ...AT]);
    await later(1000);
    expect(shown()).toBe(first);
    expect(look).toHaveBeenCalledOnce();
  });

  it("shuts at once when the person presses, types or scrolls", async () => {
    const { rests } = watched();
    rests([ticket, ...AT]);
    await later();
    rests([null]);
    expect(shown()).toBeNull();
  });

  it.each([
    ["presses", () => document.body.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }))],
    ["types", () => document.body.dispatchEvent(new KeyboardEvent("keydown", { bubbles: true }))],
    ["scrolls", () => document.body.dispatchEvent(new Event("scroll"))],
    ["sizes the window", () => window.dispatchEvent(new Event("resize"))],
  ])("shuts at once when the person %s in Tisty, open or about to", async (_what, does) => {
    const { look, rests } = watched();
    rests([ticket, ...AT]);
    does();
    await later();
    expect(look).not.toHaveBeenCalled();
    rests([ticket, ...AT]);
    await later();
    expect(shown()).not.toBeNull();
    does();
    expect(shown()).toBeNull();
  });

  it("shuts when the frame changes size, and not when it is first measured", async () => {
    let sized = () => {};
    const letGo = vi.fn();
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(seen: () => void) {
          sized = seen;
        }
        observe() {}
        disconnect = letGo;
      },
    );
    const { rests } = watched();
    rests([ticket, ...AT]);
    sized();
    await later();
    expect(shown()).not.toBeNull();
    sized();
    expect(shown()).toBeNull();
    expect(letGo).toHaveBeenCalledOnce();
    vi.unstubAllGlobals();
  });

  it("never opens under a dialog of Tisty", async () => {
    const { rests } = watched();
    const dialog = document.createElement("div");
    dialog.setAttribute("aria-modal", "true");
    document.body.append(dialog);
    rests([ticket, ...AT]);
    await later();
    expect(shown()).toBeNull();
  });

  it("goes in right after the frame, with no layer of its own", async () => {
    const { frame, rests } = watched();
    rests([ticket, ...AT]);
    await later();
    const pane = frame.nextElementSibling as HTMLElement;
    expect(pane.contains(shown())).toBe(true);
    expect([pane.style.zIndex, pane.style.overflow]).toEqual(["", "hidden"]);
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
  const sees = (one: Element, left: number, top: number, width: number, height: number) =>
    vi.spyOn(one, "getBoundingClientRect").mockReturnValue({
      left,
      top,
      width,
      height,
      right: left + width,
      bottom: top + height,
    } as DOMRect);
  const drawn = (frame: HTMLIFrameElement, tall: number, place: Place, said = SAID) => {
    vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1000);
    vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(600);
    const pane = glanceDrawn(frame, said, place);
    const held = pane.querySelector("iframe") as HTMLIFrameElement;
    const inner = held.contentDocument as Document;
    inner.open();
    inner.write(held.srcdoc);
    inner.close();
    const box = inner.querySelector<HTMLElement>(".glance") as HTMLElement;
    Object.defineProperty(box, "offsetHeight", { value: tall, configurable: true });
    held.dispatchEvent(new Event("load"));
    return { pane, held, inner, box };
  };
  const px = (one: HTMLElement) =>
    [one.style.left, one.style.top].map((at) => Number.parseFloat(at));
  const wide = ({ style }: HTMLElement) =>
    [style.width, style.height].map((at) => Number.parseFloat(at));

  afterEach(() => vi.restoreAllMocks());

  it("takes no press, no focus and runs nothing", () => {
    const frame = framed();
    const { held } = drawn(frame, 100, AT, { ...SAID, html: "<script>parent.ran = true</script>" });
    expect(held.getAttribute("sandbox")).toBe("allow-same-origin");
    expect(held.style.pointerEvents).toBe("none");
    expect(held.tabIndex).toBe(-1);
    expect(held.referrerPolicy).toBe("no-referrer");
  });

  it("opens under the link where there is room", () => {
    const frame = framed();
    sees(frame, 100, 50, 600, 500);
    const { pane, held, inner } = drawn(frame, 120, [0.25, 0.2, 0.3]);
    expect([...px(pane), ...wide(pane)]).toEqual([100, 50, 600, 500]);
    expect(held.style.visibility).toBe("visible");
    // From the pane: the link's left, and its bottom and 6 more, less the 24 kept round the box.
    expect(px(held)).toEqual([0.25 * 600 - 24, 0.3 * 500 + 6 - 24]);
    expect(inner.querySelector(".glance-title")?.textContent).toBe("Viajes › Hoteles");
  });

  it("opens over the link where it does not fit under, a margin from the frame's right", () => {
    const frame = framed();
    sees(frame, 100, 50, 600, 500);
    const { held } = drawn(frame, 180, [0.9, 0.7, 0.8]);
    expect(px(held)).toEqual([600 - 360 - 12 - 24, 0.7 * 500 - 6 - 180 - 24]);
  });

  it("is only as tall and as wide as the frame has room for", () => {
    const frame = framed();
    sees(frame, 0, 0, 300, 200);
    const { held, box } = drawn(frame, 280, [0, 0.4, 0.5]);
    expect(box.style.maxHeight).toBe(`${200 - 100 - 6 - 12}px`);
    expect(wide(held)[0]).toBe(300 - 24 + 48);
  });

  it("stays in what is seen of a frame that is scrolled out of its place", () => {
    const frame = framed();
    const scrolls = document.createElement("div");
    scrolls.style.overflow = "auto";
    document.body.append(scrolls);
    scrolls.append(frame);
    sees(scrolls, 100, 100, 700, 300);
    sees(frame, 100, -200, 700, 2000);
    const { pane } = drawn(frame, 100, [0, 0.2, 0.21]);
    expect([...px(pane), ...wide(pane)]).toEqual([100, 100, 700, 300]);
  });

  it("lies in the frame of a page whose text is zoomed", () => {
    const frame = framed();
    document.documentElement.style.zoom = "1.5";
    sees(frame, 150, 90, 600, 450);
    const { pane, held } = drawn(frame, 120, [0.2, 0.2, 0.3]);
    document.documentElement.style.zoom = "";
    expect([...px(pane), ...wide(pane)]).toEqual([100, 60, 400, 300]);
    expect(px(held)[1]).toBe(0.3 * 300 + 6 - 24);
  });

  it("shows nothing where there is no room for a few lines", () => {
    const frame = framed();
    sees(frame, 0, 0, 600, 60);
    const { held } = drawn(frame, 100, [0, 0.4, 0.6]);
    expect(held.style.visibility).toBe("hidden");
  });
});
