// Focus mode in the real sheet, whose own rules can win over the ones it writes: the line at the middle, the rest faint, and Esc out.
import assert from "node:assert/strict";
import { after, afterEach, before, describe, it } from "node:test";
import { driving, inSheet, keyed, newPage, SLOW, welcomed, written } from "./session.mjs";

const run = driving("focus-mode");
const FAINT = 0.5;
// Half a line of text, more than a caret at the middle is ever off by.
const NEAR = 14;

const inMode = () => run.browser.execute(() => document.querySelector("[data-shell][data-focused]") !== null);
const becomes = (on) =>
  run.browser.waitUntil(async () => (await inMode()) === on, {
    timeout: SLOW,
    timeoutMsg: on ? "the mode never began" : "the mode never ended",
  });
const turned = async (on) => {
  await run.browser.keys(["Control", "Shift", "f"]);
  await becomes(on);
  await run.browser.pause(500);
};

const stood = () =>
  inSheet(run.browser, () =>
    run.browser.execute(() => {
      const node = getSelection().anchorNode;
      const element = node.nodeType === 1 ? node : node.parentElement;
      const line = element.closest(".cm-line, .page > [data-at]");
      const drawn = [...line.parentElement.children].filter((one) => one.textContent.trim());
      const { top, height } = line.getBoundingClientRect();
      const row = document.querySelector(".page-dateline")?.getBoundingClientRect();
      const title = document.querySelector(".page > h1")?.getBoundingClientRect();
      return {
        off: Math.abs(top + height / 2 - innerHeight / 2),
        own: Number(getComputedStyle(line).opacity),
        others: [...new Set(drawn.filter((one) => one !== line).map((one) => Number(getComputedStyle(one).opacity)))],
        aside: [...document.querySelectorAll(".page-dateline:not([hidden]), .page-more-row > button")].map((one) => Number(getComputedStyle(one).opacity)),
        dated: !row || !title?.height || (row.top > title.top && row.bottom < title.bottom),
      };
    }),
  );

const centredAndAlone = async (where) => {
  const now = await stood();
  assert.ok(now.off <= NEAR, `${where}: the line is ${now.off} px off the middle`);
  assert.equal(now.own, 1, `${where}: the line being written is faint`);
  assert.deepEqual(now.others, [FAINT], `${where}: the others are not faint`);
  assert.ok(now.aside.every((one) => one === FAINT), `${where}: the date or its menu is not faint: ${now.aside}`);
  assert.ok(now.dated, `${where}: the date left its title`);
};

describe("focus mode", { concurrency: false }, () => {
  before(run.open);
  afterEach(run.shot);
  after(run.done);

  it("writes a document longer than the window", async () => {
    await welcomed(run.browser);
    await run.browser.execute(() => {
      localStorage.setItem("tisty.focus", JSON.stringify({ count: true, dim: true, typewriter: true, full: false }));
      dispatchEvent(new StorageEvent("storage", { key: "tisty.focus" }));
    });
    await newPage(run.browser, run.home);
    await keyed(run.browser, "Plan de huerto", 0);
    for (let at = 1; at <= 24; at += 1) {
      await run.browser.keys(["Enter"]);
      await keyed(run.browser, `linea ${at}`, 0);
    }
    await written(run.browser, "linea 24");
  });

  it("holds the last line at the middle, and the first ones too", async () => {
    await turned(true);
    await centredAndAlone("last line, on entering");
    await run.browser.keys(["Enter"]);
    await keyed(run.browser, "una mas");
    await run.browser.pause(500);
    await centredAndAlone("a new line");
    await run.browser.keys(["Control", "Home"]);
    await run.browser.keys(["ArrowDown"]);
    await run.browser.pause(500);
    await centredAndAlone("first line");
  });

  it("leaves on the first Esc", async () => {
    await run.browser.keys(["Escape"]);
    await becomes(false);
  });

  it("does the same in the Markdown view", async () => {
    await run.browser.keys(["Control", "e"]);
    await run.browser.pause(1000);
    await run.browser.keys(["Control", "End"]);
    await turned(true);
    await keyed(run.browser, " en Markdown");
    await run.browser.pause(500);
    await centredAndAlone("Markdown view");
    await run.browser.keys(["Escape"]);
    await becomes(false);
  });
});
