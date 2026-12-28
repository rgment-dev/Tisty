import { act, render } from "@testing-library/react";
import { TITLED } from "tisty-sheet";
import { describe, expect, it } from "vitest";
import type { Reaching } from "../ui/dressing";
import Frame from "../ui/Frame";
import { titleBegun, titleless } from "../ui/pageWriter";

const WORDS = '<p data-at="0-9">Be brief.</p><h1 data-at="11-18">Later</h1>';

const loaded = (rolls: boolean) => {
  const frame = (html: string, turn: number) => (
    <Frame
      html={html}
      turn={turn}
      label="page"
      tall
      rolls={rolls}
      hidden={false}
      reach={() => ({}) as Reaching}
      onReady={() => {}}
    />
  );
  const view = render(frame(WORDS, 0));
  const held = view.container.querySelector("iframe") as HTMLIFrameElement;
  const page = held.contentDocument as Document;
  page.body.innerHTML = `<article class="page">${WORDS}</article>`;
  act(() => void held.dispatchEvent(new Event("load")));
  return { page, redrawn: () => view.rerender(frame(`${WORDS}<p>More.</p>`, 1)) };
};

describe("the page of the words under a card", () => {
  it("has no title in its first line, nor once it is drawn again", () => {
    const { page, redrawn } = loaded(true);
    expect(page.querySelector(TITLED)).toBeNull();
    redrawn();
    expect(page.body.textContent).toContain("More.");
    expect(page.querySelector(TITLED)).toBeNull();
    expect(page.querySelector("h1")?.textContent).toBe("Later");
  });

  it("begins with plain words once it is left empty", () => {
    expect(titleBegun(loaded(true).page)).toBeNull();
  });

  it("leaves the title of any other page as it was", () => {
    const { page } = loaded(false);
    expect(page.querySelector(TITLED)?.textContent).toBe("Be brief.");
    expect(titleBegun(page)).toEqual({ lead: "# ", tail: "" });
  });

  it("is told apart by the block of an agent's file where no card stands over it", () => {
    const page = document.implementation.createHTMLDocument("");
    page.body.innerHTML = `<article class="page"><dl class="front agent-card"></dl>${WORDS}</article>`;
    expect(titleless(page)).toBe(true);
  });
});
