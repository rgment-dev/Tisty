import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { RecordAsked } from "../api/recording";
import { fill, t } from "../locales";
import Recording from "../Recording";

const bus = vi.hoisted(() => ({
  asked: vi.fn(),
  ended: vi.fn(() => Promise.resolve()),
  holds: vi.fn<(something: boolean) => Promise<void>>(() => Promise.resolve()),
  taken: vi.fn<(bytes: Uint8Array) => Promise<void>>(() => Promise.resolve()),
  close: undefined as undefined | ((event: { preventDefault: () => void }) => void),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    show: () => Promise.resolve(),
    setFocus: () => Promise.resolve(),
    onCloseRequested: (fn: typeof bus.close) => {
      bus.close = fn;
      return Promise.resolve(() => {});
    },
  }),
}));
vi.mock("../api/recording", () => ({
  recordingAsked: bus.asked,
  recordingEnded: bus.ended,
  recordingHolds: bus.holds,
  recordingTaken: bus.taken,
}));

const track = { stop: vi.fn() };
const opened = vi.fn();
let recorder: FakeRecorder | undefined;

class FakeRecorder {
  static isTypeSupported = (form: string) => form.startsWith("audio/webm");
  state = "inactive";
  mimeType: string;
  ondataavailable?: (event: { data: Blob }) => void;
  onstop?: () => void;
  onerror?: () => void;
  constructor(_stream: unknown, options: { mimeType: string }) {
    this.mimeType = options.mimeType;
    recorder = this;
  }
  start() {
    this.state = "recording";
  }
  stop() {
    this.state = "inactive";
    this.ondataavailable?.({ data: new Blob(["heard"]) });
    this.onstop?.();
  }
}

class FakeContext {
  createAnalyser = () => ({ fftSize: 0, getFloatTimeDomainData: () => {} });
  createMediaStreamSource = () => ({ connect: () => {} });
  close = () => Promise.resolve();
}

const asks = async (asked: Partial<RecordAsked> = {}) => {
  bus.asked.mockResolvedValue({ who: "Voice notes", kind: "sound", seconds: 60, ...asked });
  const drawn = render(<Recording />);
  await screen.findByRole("button", { name: t("cancel") });
  return drawn;
};
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const button = (name: string) => screen.findByRole("button", { name });

const recorded = async () => {
  press(t("recordStart"));
  await button(t("recordStop"));
};

beforeEach(() => {
  vi.clearAllMocks();
  recorder = undefined;
  opened.mockResolvedValue({ getTracks: () => [track] });
  vi.stubGlobal("MediaRecorder", FakeRecorder);
  vi.stubGlobal("AudioContext", FakeContext);
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia: opened },
  });
  URL.createObjectURL = vi.fn(() => "blob:taken");
  URL.revokeObjectURL = vi.fn();
});

describe("the window that records", () => {
  it("says who asks and touches no device until the person starts", async () => {
    await asks();

    expect(screen.getByText(fill("recordSoundWhy", "Voice notes"))).toBeTruthy();
    expect(opened).not.toHaveBeenCalled();
  });

  it("says it is recording for as long as it is, and hands over only what is accepted", async () => {
    await asks();
    await recorded();
    expect(screen.getByRole("status").textContent).toBe(t("recordGoing"));

    press(t("recordStop"));
    await button(t("recordUse"));
    expect(screen.queryByRole("status")).toBeNull();
    expect(track.stop).toHaveBeenCalled();
    expect(bus.taken).not.toHaveBeenCalled();

    press(t("recordUse"));
    await waitFor(() => expect(bus.taken).toHaveBeenCalledTimes(1));
    expect(new TextDecoder().decode(bus.taken.mock.calls[0]?.[0])).toBe("heard");
  });

  it("lets go of the microphone and hands nothing over when it is discarded halfway", async () => {
    await asks();
    await recorded();

    press(t("recordDiscard"));

    expect(track.stop).toHaveBeenCalled();
    expect(recorder?.state).toBe("inactive");
    expect(bus.ended).toHaveBeenCalledWith("declined");
    expect(bus.taken).not.toHaveBeenCalled();
    expect(URL.createObjectURL).not.toHaveBeenCalled();
  });

  it("stops by itself when the time is up", async () => {
    await asks({ seconds: 0.05 });
    await recorded();

    expect(await button(t("recordUse"))).toBeTruthy();
  });

  it("says when it has something to lose, and when it no longer does", async () => {
    await asks();
    expect(bus.holds).not.toHaveBeenCalled();
    await recorded();
    expect(bus.holds.mock.calls).toEqual([[true]]);
    press(t("recordStop"));
    await button(t("recordUse"));
    expect(bus.holds).toHaveBeenCalledTimes(1);

    press(t("recordAgain"));
    await button(t("recordStop"));
    expect(bus.holds.mock.calls).toEqual([[true], [false], [true]]);
  });

  it("asks before closing over a recording, and closes at once when there is none", async () => {
    await asks();
    const event = { preventDefault: vi.fn() };
    await recorded();

    act(() => bus.close?.(event));
    expect(screen.getByText(t("recordLeave"))).toBeTruthy();
    expect(bus.ended).not.toHaveBeenCalled();

    press(t("recordStay"));
    expect(await button(t("recordStop"))).toBeTruthy();

    act(() => bus.close?.(event));
    press(t("recordDiscard"));
    expect(bus.ended).toHaveBeenCalledWith("declined");
  });

  it.each([
    ["NotAllowedError", "recordBarredSound", "barred"],
    ["NotFoundError", "recordAbsentSound", "absent"],
    ["NotReadableError", "recordFailedSound", "failed"],
  ] as const)("says what went wrong on %s, and leaves saying so", async (name, said, how) => {
    opened.mockRejectedValue(new DOMException("no", name));
    await asks();

    press(t("recordStart"));
    expect((await screen.findByRole("alert")).textContent).toBe(t(said));
    expect(screen.getByRole("button", { name: t("tryAgain") })).toBeTruthy();

    press(t("cancel"));
    expect(bus.ended).toHaveBeenCalledWith(how);
  });

  it("keeps what was recorded when Tisty could not take it", async () => {
    bus.taken.mockRejectedValueOnce({ code: "cannotRead" });
    await asks();
    await recorded();
    press(t("recordStop"));
    await button(t("recordUse"));

    press(t("recordUse"));

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect((await button(t("recordUse"))).hasAttribute("disabled")).toBe(false);
    expect(URL.revokeObjectURL).not.toHaveBeenCalled();
  });

  it("keeps the recording there was when it cannot record again", async () => {
    await asks();
    await recorded();
    press(t("recordStop"));
    await button(t("recordUse"));
    opened.mockRejectedValue(new DOMException("no", "NotFoundError"));

    press(t("recordAgain"));

    expect((await screen.findByRole("alert")).textContent).toBe(t("recordAbsentSound"));
    press(t("recordUse"));
    await waitFor(() => expect(bus.taken).toHaveBeenCalledTimes(1));
  });

  it("lets go of a device that opened after the window was gone", async () => {
    let opens: (stream: unknown) => void = () => {};
    opened.mockReturnValue(new Promise((done) => (opens = done)));
    const drawn = await asks();
    press(t("recordStart"));

    drawn.unmount();
    await act(async () => opens({ getTracks: () => [track] }));

    expect(track.stop).toHaveBeenCalled();
  });
});

describe("the window that takes a photo", () => {
  it("turns the camera on only when asked, says so, and lets go of it on leaving", async () => {
    await asks({ kind: "photo" });
    expect(opened).not.toHaveBeenCalled();

    press(t("recordCamera"));
    await button(t("recordShoot"));
    expect(screen.getByRole("status").textContent).toBe(t("recordCameraOn"));

    press(t("cancel"));
    expect(track.stop).toHaveBeenCalled();
    expect(bus.ended).toHaveBeenCalledWith("declined");
  });
});
