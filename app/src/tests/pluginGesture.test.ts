import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { GESTURE_MS, handOf, handWhile, ON_ITS_WAY_MS, oneGesture } from "../plugins/kept/gesture";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

const settled = <T>(work: Promise<T>) => {
  void vi.advanceTimersByTimeAsync(ON_ITS_WAY_MS);
  return work;
};

describe("a gesture of the person", () => {
  it("is worth nothing until there is one", async () => {
    await expect(settled(oneGesture().claim())).resolves.toBeUndefined();
  });

  it("is spent once, and the next one is worth another", async () => {
    const gesture = oneGesture();
    gesture.made();
    const claim = await gesture.claim();
    expect([claim?.(), claim?.()]).toEqual([true, false]);
    await expect(settled(gesture.claim())).resolves.toBeUndefined();

    gesture.made();
    expect((await gesture.claim())?.()).toBe(true);
  });

  it("goes to the first of two calls that spends it", async () => {
    const gesture = oneGesture();
    gesture.made();
    const [one, other] = await Promise.all([gesture.claim(), gesture.claim()]);
    expect([other?.(), one?.()]).toEqual([true, false]);
  });

  it("does not add up", async () => {
    const gesture = oneGesture();
    gesture.made();
    gesture.made();
    expect((await gesture.claim())?.()).toBe(true);
    await expect(settled(gesture.claim())).resolves.toBeUndefined();
  });

  it("runs out before it is claimed, never after", async () => {
    const gesture = oneGesture();
    gesture.made();
    vi.advanceTimersByTime(GESTURE_MS - 1);
    const claim = await gesture.claim();
    vi.advanceTimersByTime(60_000);
    expect(claim?.()).toBe(true);

    gesture.made();
    vi.advanceTimersByTime(GESTURE_MS);
    await expect(settled(gesture.claim())).resolves.toBeUndefined();
  });

  it("stands for one write each, the oldest first, apart from what it opens", async () => {
    const gesture = oneGesture();
    gesture.made();
    gesture.made();
    expect((await gesture.claim())?.()).toBe(true);
    await expect(gesture.press()).resolves.toBeDefined();
    await expect(gesture.press()).resolves.toBeDefined();
    await expect(settled(gesture.press())).resolves.toBeUndefined();
  });

  it("stands for no write past its second, but for one told to try again", async () => {
    const gesture = oneGesture();
    gesture.made();
    const press = await gesture.press();
    vi.advanceTimersByTime(GESTURE_MS);
    press?.back();
    const again = await gesture.press();
    expect(again).toBeDefined();
    vi.advanceTimersByTime(10_000);
    again?.back();
    await expect(settled(gesture.press())).resolves.toBeUndefined();

    gesture.made();
    vi.advanceTimersByTime(GESTURE_MS);
    await expect(settled(gesture.press())).resolves.toBeUndefined();
  });

  it("counts when it comes just after the call it brought, and no later", async () => {
    const gesture = oneGesture();
    const soon = gesture.claim();
    vi.advanceTimersByTime(ON_ITS_WAY_MS - 1);
    gesture.made();
    expect((await soon)?.()).toBe(true);

    const late = gesture.claim();
    vi.advanceTimersByTime(ON_ITS_WAY_MS);
    await expect(late).resolves.toBeUndefined();
    gesture.made();
    expect(gesture.recent()).toBe(true);
  });

  it("lasts as long as it is told, for one call alone", async () => {
    const gesture = oneGesture(Number.POSITIVE_INFINITY);
    gesture.made();
    vi.advanceTimersByTime(60_000);
    expect((await gesture.claim())?.()).toBe(true);
    await expect(settled(gesture.claim())).resolves.toBeUndefined();
  });

  it("tells when it was, waiting for one on its way, and never of an old one", async () => {
    const gesture = oneGesture();
    await expect(settled(gesture.when())).resolves.toBeUndefined();
    const coming = gesture.when();
    vi.advanceTimersByTime(15);
    gesture.made();
    const at = performance.now();
    await expect(coming).resolves.toBe(at);
    vi.advanceTimersByTime(GESTURE_MS);
    await expect(settled(gesture.when())).resolves.toBeUndefined();
  });

  it("takes a yes for one more question alone, and keeps the click beside it", async () => {
    const gesture = oneGesture();
    gesture.agreed();
    await expect(settled(gesture.claim())).resolves.toBeUndefined();
    expect((await gesture.claimToAsk())?.()).toBe(true);
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();

    gesture.made();
    gesture.agreed();
    expect((await gesture.claimToAsk())?.()).toBe(true);
    expect((await gesture.claim())?.()).toBe(true);
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();

    gesture.agreed();
    vi.advanceTimersByTime(GESTURE_MS);
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();
  });

  it("leaves nothing after a no, not even what was claimed before it", async () => {
    const gesture = oneGesture();
    gesture.agreed();
    gesture.made();
    const claim = await gesture.claim();
    gesture.refused();
    expect(claim?.()).toBe(false);
    await expect(settled(gesture.claim())).resolves.toBeUndefined();
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();

    gesture.made();
    expect((await gesture.claim())?.()).toBe(true);
  });

  it("is given back for one more question, and never past its second", async () => {
    const gesture = oneGesture();
    gesture.made();
    const quiet = await gesture.claimToAsk();
    expect(quiet?.()).toBe(true);
    vi.advanceTimersByTime(GESTURE_MS - 1);
    quiet?.back();
    const asks = await gesture.claimToAsk();
    expect(asks?.()).toBe(true);
    quiet?.back();
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();

    gesture.made();
    const slow = await gesture.claimToAsk();
    expect(slow?.()).toBe(true);
    vi.advanceTimersByTime(GESTURE_MS);
    slow?.back();
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();
  });

  it("is given back by whoever spent it alone, and never after a no", async () => {
    const gesture = oneGesture();
    gesture.made();
    const [spends, late] = await Promise.all([gesture.claimToAsk(), gesture.claimToAsk()]);
    expect([spends?.(), late?.()]).toEqual([true, false]);
    late?.back();
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();

    gesture.refused();
    spends?.back();
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();
  });

  it("was recent whether or not it was spent", async () => {
    const gesture = oneGesture();
    expect(gesture.recent()).toBe(false);
    gesture.made();
    (await gesture.claim())?.();
    expect(gesture.recent()).toBe(true);
    vi.advanceTimersByTime(GESTURE_MS);
    expect(gesture.recent()).toBe(false);
  });
});

describe("the hand of the person", () => {
  it("is worth nothing once they left, even claimed before", async () => {
    let here = true;
    const gesture = oneGesture();
    const hand = handWhile(() => here, gesture);
    gesture.made();
    const claim = await hand.claim();
    here = false;
    expect(claim?.()).toBe(false);
    await expect(hand.claim()).resolves.toBeUndefined();
  });

  it("gives nothing back once they left", async () => {
    let here = true;
    const gesture = oneGesture();
    const hand = handWhile(() => here, gesture);
    gesture.made();
    const claim = await hand.claimToAsk();
    expect(claim?.()).toBe(true);
    here = false;
    claim?.back();
    await expect(settled(gesture.claimToAsk())).resolves.toBeUndefined();
  });

  it("lasts as long as the command they ran", async () => {
    let running = true;
    const hand = handOf(() => running);
    const claim = await hand.claim();
    expect([claim?.(), claim?.()]).toEqual([true, true]);
    running = false;
    expect(claim?.()).toBe(false);
    await expect(hand.claim()).resolves.toBeUndefined();
  });
});
