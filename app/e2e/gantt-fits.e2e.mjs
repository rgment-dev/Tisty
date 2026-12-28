// T19-38: a Gantt was drawn as wide as the window, so its title and last bars fell past the page's column.
import assert from "node:assert/strict";
import { after, afterEach, before, describe, it } from "node:test";
import { found } from "./plugins/page.mjs";
import { driving, inSheet, SLOW, seen, welcomed, written } from "./session.mjs";

const run = driving("gantt-fits");
// The guide comes with its diagrams drawn, which show while no plugin draws them.
const GUIDE_PAGE = "Uno de cada cosa";
const NAMES = ["Control", "El otoño de Rina y Roger", "Paseos largos", "Refuerzo"];
const LEAD = "De Gantt:";

const invoke = (name, args) => run.browser.execute((what, given) => window.__TAURI_INTERNALS__.invoke(what, given), name, args);
const painter = async () => (await invoke("plugins_listed")).mermaid;

// The page is long, so its Gantt is brought into sight before it is waited for.
const isDrawn = (lead, byPlugin) => {
  const before = [...document.querySelectorAll(".page p")].find((one) => one.textContent.trim() === lead);
  const figure = before?.nextElementSibling;
  if (!figure) return false;
  if (byPlugin ? figure.matches(".plugin-block.drawn") && figure.querySelector(".plugin-block-picture")?.shadowRoot.querySelector("img")?.complete : figure.querySelector('svg[aria-roledescription="gantt"]')) return true;
  figure.scrollIntoView({ block: "center" });
  return false;
};

const measured = (names, lead) => {
  const figure = [...document.querySelectorAll(".page p")].find((one) => one.textContent.trim() === lead).nextElementSibling;
  const picture = figure.querySelector(".plugin-block-picture")?.shadowRoot.querySelector("img");
  const room = picture ? picture.parentElement : figure.querySelector(".diagram-sheet");
  const box = room.getBoundingClientRect();
  let drawing = room;
  let laid;
  // The words of a picture have no place of their own, so the same drawing is laid over it to read them.
  if (picture) {
    const at = picture.getBoundingClientRect();
    laid = document.body.appendChild(document.createElement("div"));
    laid.style.cssText = `position:fixed;left:${at.left}px;top:${at.top}px;width:${at.width}px;height:${at.height}px`;
    drawing = laid.attachShadow({ mode: "open" });
    drawing.innerHTML = decodeURIComponent(picture.src.slice(picture.src.indexOf(",") + 1));
    drawing.querySelector("svg").style.cssText = "display:block;width:100%;height:100%";
  }
  // A name that does not fit its bar is drawn beside it, as taskTextOutsideRight or taskTextOutsideLeft.
  const words = [...drawing.querySelectorAll("svg text")].filter((one) => names.includes(one.textContent.trim())).map((one) => {
    const at = one.getBoundingClientRect();
    return { text: one.textContent.trim(), inside: at.width > 0 && at.left >= box.left - 1 && at.right <= box.right + 1 };
  });
  laid?.remove();
  return { scrolls: room.scrollWidth > room.clientWidth + 1, words };
};

const fits = async (byPlugin) => {
  const seen = await inSheet(run.browser, async () => {
    await run.browser.waitUntil(() => run.browser.execute(isDrawn, LEAD, byPlugin), {
      timeout: SLOW,
      timeoutMsg: "the Gantt was never drawn",
    });
    return run.browser.execute(measured, NAMES, LEAD);
  });
  assert.equal(seen.scrolls, false, "the Gantt is wider than the page and scrolls");
  assert.deepEqual(seen.words.map((one) => one.text).sort(), NAMES);
  for (const one of seen.words) assert.ok(one.inside, `"${one.text}" falls outside the page`);
};

describe("T19-38 a wide Gantt", { concurrency: false }, () => {
  before(async () => {
    await run.open();
    await run.browser.setWindowSize(1600, 900).catch(() => {});
    await welcomed(run.browser);
    await found(run.browser, GUIDE_PAGE);
    await written(run.browser, GUIDE_PAGE);
  });
  afterEach(run.shot);
  after(run.done);

  it("fits the width, with its title and every bar's name, as the plugin of a window that brings one draws it", async (test) => {
    if (await painter()) await fits(true);
    else test.skip("this window was built with no plugin that draws diagrams");
  });

  it("fits the width, with its title and every bar's name, as the guide brings it, with no plugin to draw it", async () => {
    const id = await painter();
    // The window that asks for the removal is not told of it, so the page is seen in one opened after.
    if (id) {
      await invoke("plugin_remove", { id });
      await run.close();
      await run.open();
      await run.browser.setWindowSize(1600, 900).catch(() => {});
      await seen(run.browser, "Tareas");
      await found(run.browser, GUIDE_PAGE);
      await written(run.browser, GUIDE_PAGE);
    }
    await fits(false);
  });
});
