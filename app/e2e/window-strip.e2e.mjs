// The window buttons, the panel's button and the bar of the page share one line, over the sheet and never on it.
import assert from "node:assert/strict";
import { after, afterEach, before, describe, it } from "node:test";
import { driving, keyed, newPage, SLOW, welcomed, written } from "./session.mjs";

const run = driving("window-strip");

const LOOKS = ["harmony", "serene", "symmetry", "classic"];
const UNFOLD = 'button[aria-label="Desplegar la barra lateral"]';
const PAGES = [
  { page: "a wide page", window: 1640, breadth: null },
  { page: "a page squeezed between both sides", window: 1240, breadth: 480 },
];

const dressed = async (look, breadth) => {
  await run.browser.execute(
    (look, breadth) => {
      localStorage.setItem("tisty.windowLook", JSON.stringify({ look, tone: null, rightBar: "tabs", translucent: true, defaults: 2 }));
      localStorage.setItem("tisty.quietBar", JSON.stringify({ pinned: true }));
      localStorage.setItem("tisty.breadth", JSON.stringify({ width: breadth, folded: false }));
    },
    look,
    breadth,
  );
  await run.browser.refresh();
  await (await run.browser.$('[role="toolbar"]')).waitForDisplayed({ timeout: SLOW, timeoutMsg: `${look}: the pinned bar never showed` });
  const unfold = await run.browser.$(UNFOLD);
  if (await unfold.isExisting()) await unfold.click();
  await run.browser.pause(700);
};

const measured = () =>
  run.browser.execute(() => {
    const box = (one) => {
      if (!one) return null;
      const { left, right, top, bottom, width } = one.getBoundingClientRect();
      return { left, right, top, bottom, width, middle: (top + bottom) / 2 };
    };
    const corner = [...document.querySelectorAll("[data-chrome]:not([data-lights]) button")];
    return {
      look: document.documentElement.dataset.look,
      pane: box(document.querySelector("[data-pane]")),
      close: box(corner.at(-1)),
      leftmost: box(corner[0]),
      turn: box(document.querySelector("[data-side-turn]")),
      bar: box(document.querySelector('[role="toolbar"]')),
      tool: box(document.querySelector('[role="toolbar"] button')),
      sheet: box(document.querySelector("iframe[title]:not([aria-label]):not([aria-hidden])")),
    };
  });

describe("the strip over the sheet", { concurrency: false }, () => {
  before(run.open);
  afterEach(run.shot);
  after(run.done);

  it("writes a document to measure over", async () => {
    await welcomed(run.browser);
    await newPage(run.browser, run.home);
    await keyed(run.browser, "La franja sobre la hoja");
    await written(run.browser, "sobre la hoja");
  });

  for (const look of LOOKS)
    for (const { page, window, breadth } of PAGES)
      it(`holds the three on one line, ${look}, ${page}`, async () => {
        await run.browser.setWindowSize(window, 900);
        await dressed(look, breadth);
        const now = await measured();
        const said = `${look}, ${page}: ${JSON.stringify(now)}`;
        for (const part of ["pane", "close", "leftmost", "turn", "bar", "tool", "sheet"])
          assert.ok(now[part]?.width > 0, `no ${part} to measure; ${said}`);
        assert.equal(now.look, look, said);
        if (breadth) assert.ok(now.sheet.width < 600, `the page is not narrow; ${said}`);
        const middles = [now.close.middle, now.turn.middle, now.tool.middle];
        assert.ok(Math.max(...middles) - Math.min(...middles) <= 0.5, `the centres differ: close ${middles[0]}, panel ${middles[1]}, bar ${middles[2]}; ${said}`);
        for (const part of ["close", "turn", "bar"])
          assert.ok(now[part].bottom <= now.sheet.top + 0.5, `${part} lies on the sheet; ${said}`);
        assert.ok(now.bar.right <= Math.min(now.turn.left, now.leftmost.left) + 0.5, `the bar runs over the buttons; ${said}`);
      });
});
