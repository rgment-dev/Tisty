// The row a plugin made for API 1.0 gives to a type of document: it stands before there is any, opens or makes it, gathers the rest and takes its number.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, describe, it } from "node:test";
import { driving, keyed, livePages, pressed, SLOW, seen, welcomed } from "../session.mjs";
import { installed } from "./installed.mjs";

const run = driving("plugin-rows");
const ROW = "Recetario";
const FRAME = 'iframe[aria-label="Made for 1.0"]:not([aria-hidden="true"] *)';

// The sidebar folds to its icons by itself in a narrow window, with no tree in it.
const unfolded = async () => {
  const unfold = await run.browser.$('button[aria-label="Desplegar la barra lateral"]');
  if (await unfold.isExisting()) await unfold.click();
  await (await run.browser.$("[data-tree]")).waitForDisplayed({ timeout: SLOW, timeoutMsg: "the sidebar never showed its tree" });
};
const row = async (title = ROW) => {
  await unfolded();
  return run.browser.$(`//*[@data-tree]//button[@data-row][./span[text()="${title}"]]`);
};
const press = async (one) => {
  await one.waitForClickable({ timeout: SLOW });
  await one.click();
};
const invoke = (name, args) => run.browser.execute((what, given) => window.__TAURI_INTERNALS__.invoke(what, given), name, args);
// Where an official already shows the diary, Tisty asks which of the two does.
const chosen = async () => {
  const ways = await invoke("plugin_sheet_ways");
  if (!ways.some((one) => one.fresh.length > 0)) return;
  const use = await run.browser.$('//*[@role="dialog"]//button[text()="Usar Made for 1.0"]');
  await press(use);
  await use.waitForExist({ reverse: true, timeout: SLOW, timeoutMsg: "the question of who shows the diary is still open" });
};
const recipes = async () => (await invoke("docs")).docs.filter((one) => one.kinds?.includes("made-for-1-0/recipe"));
const inPage = async (id) => {
  const frame = await run.browser.$(FRAME);
  await frame.waitForExist({ timeout: SLOW, timeoutMsg: "the plugin's page never showed the document of its row" });
  await run.browser.switchFrame(frame);
  try {
    const ready = () => run.browser.execute(() => document.documentElement.dataset.ready === "yes");
    await run.browser.waitUntil(ready, { timeout: SLOW, timeoutMsg: "the page of the row never opened" });
    if (!id) return;
    await run.browser.execute((which) => document.getElementById(which).click(), id);
    const answer = () => run.browser.execute(() => document.getElementById("answer").textContent);
    await run.browser.waitUntil(async () => (await answer()) !== "", { timeout: SLOW });
    assert.equal(await answer(), "taken");
  } finally {
    await run.browser.switchFrame(null);
  }
};

describe("the row of a type of document, from a plugin made for API 1.0", { concurrency: false }, () => {
  before(async () => {
    await run.open();
    await welcomed(run.browser);
    await run.close();
    installed(run.home, "made-for-1-0");
    await run.open();
    await seen(run.browser, "Tareas");
    await (await row()).waitForDisplayed({ timeout: SLOW });
    await chosen();
  });
  afterEach(run.shot);
  after(run.done);

  it("stands before there is any document, and opening it makes the one", async () => {
    assert.equal((await recipes()).length, 0);
    await press(await row());
    await inPage();
    const [made, ...more] = await recipes();
    assert.deepEqual([made.title, more.length], [ROW, 0]);
  });

  it("opens the same one again and makes no other", async () => {
    const before = livePages(run.home).length;
    await pressed(run.browser, "nav-tasks");
    await press(await row());
    await inPage();
    assert.equal((await recipes()).length, 1);
    assert.equal(livePages(run.home).length, before);
    assert.equal(await (await row()).getAttribute("aria-current"), "true");
  });

  it("shows the number its plugin gives it", async () => {
    await inPage("count");
    await run.browser.waitUntil(async () => (await (await row()).getText()).includes("7"), { timeout: SLOW, timeoutMsg: "the row never showed its number" });
  });

  it("offers in its menu the command of its plugin and what hides it", async () => {
    await (await row()).click({ button: "right" });
    await seen(run.browser, "Mezclar las recetas");
    await seen(run.browser, "Ocultar de la barra");
    await run.browser.keys("Escape");
  });

  it("opens the page of today from the row of the diary, in the words of its plugin", async () => {
    const month = async () => (await invoke("docs")).docs.some((one) => one.diary && one.pageOf);
    assert.equal(await month(), false);
    await press(await row("Bitacora"));
    await run.browser.waitUntil(month, { timeout: SLOW, timeoutMsg: "no page of today was made" });
  });

  it("keeps the other documents of its type under it", async () => {
    const from = join(run.home, "sopa.md");
    writeFileSync(from, "---\nkind: made-for-1-0/recipe\n---\n\n# Sopa de ajo\n\nAjo y pan.\n");
    await invoke("doc_import", { from, folder: null });
    // The import went past the window, which reads the library again as it opens today.
    await press(await row("Bitacora"));
    await unfolded();
    const turn = await run.browser.$(`button[aria-label="Ver las páginas de ${ROW}"]`);
    await press(turn);
    const under = await run.browser.$(`//li[.//button[@data-row]/span[text()="${ROW}"]]/ul//span[text()="Sopa de ajo"]`);
    await under.waitForDisplayed({ timeout: SLOW, timeoutMsg: "the second recipe is not under its row" });
  });

  it("is in the palette by its name", async () => {
    await pressed(run.browser, "nav-tasks");
    await run.browser.keys(["Control", "Shift", "p"]);
    await run.browser.pause(500);
    await keyed(run.browser, ROW, 0);
    const found = await run.browser.$(`//*[@role="option"][contains(., "${ROW} · Made for 1.0")]`);
    await press(found);
    await inPage();
  });

  it("goes when its plugin takes it away, and its documents stand among the rest", async () => {
    await inPage("away");
    await (await row()).waitForExist({ reverse: true, timeout: SLOW, timeoutMsg: "the row is still there" });
    assert.equal((await recipes()).length, 2);
  });
});
