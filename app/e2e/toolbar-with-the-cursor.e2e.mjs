// The document's bar, not pinned, shows while the cursor is in the sheet and holds still while it is used.
import assert from "node:assert/strict";
import { after, afterEach, before, describe, it } from "node:test";
import { byId, driving, inSheet, keyed, newPage, savedMarkdown, SLOW, welcomed, written } from "./session.mjs";

const run = driving("toolbar-with-the-cursor");
const BAR = '[role="toolbar"][aria-label="Barra de herramientas"]';

const state = () =>
  run.browser.execute((BAR) => {
    const bar = document.querySelector(BAR);
    return {
      shown: Boolean(bar),
      same: Boolean(bar) && bar === window.barKept,
      stood: Boolean(bar) && JSON.stringify(bar.getBoundingClientRect()) === window.barStood,
      redrawn: window.barRedrawn ?? 0,
      holdsKeys: Boolean(bar?.contains(document.activeElement)),
    };
  }, BAR);

const watched = () =>
  run.browser.execute((BAR) => {
    window.barKept = document.querySelector(BAR);
    window.barStood = JSON.stringify(window.barKept?.getBoundingClientRect());
    window.barRedrawn = 0;
    window.barWatch?.disconnect();
    window.barWatch = new MutationObserver((all) => {
      for (const one of all)
        for (const node of [...one.removedNodes, ...one.addedNodes])
          if (node.nodeType === 1 && (node.matches(BAR) || node.querySelector(BAR))) window.barRedrawn += 1;
    });
    window.barWatch.observe(document.body, { childList: true, subtree: true });
  }, BAR);

const becomes = (shown) =>
  run.browser.waitUntil(async () => (await state()).shown === shown, {
    timeout: SLOW,
    timeoutMsg: shown ? "the bar never showed" : "the bar never left",
  });

const wordsAt = async () => {
  const frame = await run.browser.execute(() => {
    const { left, top } = document.querySelector("iframe[title]:not([aria-label]):not([aria-hidden])").getBoundingClientRect();
    return [left, top];
  });
  const lines = await inSheet(run.browser, () =>
    run.browser.execute(() =>
      [...document.querySelector(".page").children].slice(0, 3).map((one) => {
        const { left, top } = one.getBoundingClientRect();
        return [left, top];
      }),
    ),
  );
  return [frame, lines];
};

const clicked = (words) =>
  inSheet(run.browser, async () => (await run.browser.$(`//*[contains(@class,"page")]//*[contains(text(),"${words}")]`)).click());

const tasks = async () => (await byId(run.browser, "nav-tasks")).click();

const reopened = async () => {
  await run.browser.keys(["Control", "k"]);
  await run.browser.pause(500);
  await run.browser.keys(["Control", "a"]);
  await keyed(run.browser, "Cursor en la hoja", 0);
  await run.browser.pause(700);
  const found = await run.browser.$$('//*[text()="Cursor en la hoja"]');
  for (let at = found.length - 1; at >= 0; at -= 1)
    if (await found[at].isClickable()) {
      await found[at].click();
      break;
    }
  await run.browser.pause(800);
};

describe("the bar and the cursor in the sheet", { concurrency: false }, () => {
  before(run.open);
  afterEach(run.shot);
  after(run.done);

  it("writes a document to work on", async () => {
    await welcomed(run.browser);
    await newPage(run.browser, run.home);
    await keyed(run.browser, "Cursor en la hoja");
    for (const line of ["primera linea", "naranja verde"]) {
      await keyed(run.browser, ["Enter"]);
      await keyed(run.browser, line);
    }
    await written(run.browser, "naranja verde");
  });

  it("shows with the cursor, stays as one node while typing and moves no word", async () => {
    await tasks();
    await reopened();
    await tasks();
    await becomes(false);
    await reopened();
    await clicked("primera");
    await becomes(true);
    const shownAt = await wordsAt();
    await watched();
    await run.browser.keys(["End"]);
    for (const line of ["otra mas", "y la ultima"]) {
      await keyed(run.browser, ["Enter"]);
      await keyed(run.browser, line);
    }
    await run.browser.pause(1000);
    assert.deepEqual(await state(), { shown: true, same: true, stood: true, redrawn: 0, holdsKeys: false });
    assert.deepEqual((await wordsAt())[0], shownAt[0], "the sheet moved while typing");
    const written = await wordsAt();
    const pane = await run.browser.execute(() => document.querySelector("[data-pane]").getBoundingClientRect().left);
    await run.browser
      .action("pointer")
      .move({ x: Math.round((pane + written[0][0]) / 2), y: 500 })
      .down()
      .up()
      .perform();
    await becomes(false);
    assert.deepEqual(await wordsAt(), written, "the words moved as the bar left");
  });

  it("holds still while its buttons and its menu are used", async () => {
    const press = async (label) => (await run.browser.$(`${BAR} button[aria-label^="${label}"]`)).click();
    for (const [label, words] of [
      ["Negrita", "naranja"],
      ["Destacar", "primera"],
      ["Enlace", "otra"],
    ]) {
      await clicked(words);
      await run.browser.keys(["End"]);
      await run.browser.keys(["Control", "Shift", "ArrowLeft"]);
      await becomes(true);
      await watched();
      await press(label);
      await run.browser.pause(900);
      assert.deepEqual(await state(), { shown: true, same: true, stood: true, redrawn: 0, holdsKeys: false }, label);
    }
    await keyed(run.browser, "https://example.com", 10);
    await keyed(run.browser, ["Enter"]);
    await run.browser.pause(1200);
    assert.deepEqual(await state(), { shown: true, same: true, stood: true, redrawn: 0, holdsKeys: false }, "the link's address");
    await clicked("ultima");
    await watched();
    await press("Más herramientas");
    await (await run.browser.$('[role="menu"]')).waitForDisplayed({ timeout: SLOW });
    await run.browser.keys(["Escape"]);
    await run.browser.pause(600);
    const now = await state();
    assert.ok(now.shown && now.same && now.stood && now.redrawn === 0, `the menu moved the bar: ${JSON.stringify(now)}`);
    const { text } = await savedMarkdown(run.home, "Cursor en la hoja");
    for (const kept of [/\*\*verde\*\*/, /==linea==/, /\]\(/]) assert.match(text, kept);
  });

  it("leaves with the cursor and comes back with it", async () => {
    await clicked("naranja");
    await becomes(true);
    await tasks();
    await becomes(false);
    await reopened();
    await clicked("naranja");
    await becomes(true);
  });

  it("takes the keys on Ctrl+F1 and gives them back where the cursor was", async () => {
    await clicked("naranja");
    await run.browser.keys(["End"]);
    for (let at = 0; at < 3; at += 1) await run.browser.keys(["ArrowLeft"]);
    const before = await savedMarkdown(run.home, "Cursor en la hoja");
    assert.match(before.text, /^naranja \*\*verde\*\*$/m);
    await run.browser.keys(["Control", "F1"]);
    await run.browser.waitUntil(async () => (await state()).holdsKeys, { timeout: SLOW, timeoutMsg: "Ctrl+F1 did not reach the bar" });
    await run.browser.keys(["Escape"]);
    await run.browser.pause(600);
    assert.equal((await state()).holdsKeys, false, "Escape left the keys in the bar");
    await keyed(run.browser, "Q");
    const after = await savedMarkdown(run.home, "Cursor en la hoja", { held: (text) => text.includes("Q") });
    assert.equal(after.text, before.text.replace("**verde**", "**veQrde**"), "the key was not written where the cursor was");
  });
});
