import { describe, expect, it } from "vitest";
import { oneBehind } from "../api/oneBehind";

const slow = () => {
  const answers: { then: (said: number) => void; fail: (why: unknown) => void }[] = [];
  const ask = oneBehind(() => new Promise<number>((then, fail) => answers.push({ then, fail })));
  return { answers, ask };
};

describe("asking the same thing many times", () => {
  it("keeps one question out and one behind it, however many ask", async () => {
    const { answers, ask } = slow();
    const first = ask();
    const rest = [ask(), ask(), ask()];
    expect(answers).toHaveLength(1);

    answers[0].then(1);
    expect(await first).toBe(1);
    await Promise.resolve();
    expect(answers).toHaveLength(2);

    answers[1].then(2);
    expect(await Promise.all(rest)).toEqual([2, 2, 2]);
    expect(answers).toHaveLength(2);
  });

  it("never answers with what was asked before", async () => {
    const { answers, ask } = slow();
    ask();
    const later = ask();
    answers[0].then(1);
    await new Promise((then) => setTimeout(then));
    answers[1].then(2);
    expect(await later).toBe(2);
  });

  it("joins the one behind when asked by whoever hears the first answer", async () => {
    const { answers, ask } = slow();
    const again = ask().then(() => ask());
    const later = ask();
    answers[0].then(1);
    await new Promise((then) => setTimeout(then));
    expect(answers).toHaveLength(2);
    answers[1].then(2);
    expect(await Promise.all([again, later])).toEqual([2, 2]);
  });

  it("asks the one behind though the one out fails", async () => {
    const { answers, ask } = slow();
    const first = ask();
    const later = ask();
    answers[0].fail("no");
    await expect(first).rejects.toBe("no");
    await new Promise((then) => setTimeout(then));
    answers[1].then(2);
    expect(await later).toBe(2);
    const again = ask();
    answers[2].then(3);
    expect(await again).toBe(3);
  });
});
