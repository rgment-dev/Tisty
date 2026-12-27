import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { Reaching } from "../ui/dressing";
import Frame from "../ui/Frame";

const framed = (lang?: string | null) =>
  render(
    <Frame
      html=""
      turn={0}
      label="page"
      tall={false}
      hidden={false}
      lang={lang}
      reach={() => ({}) as Reaching}
      onReady={() => {}}
    />,
  );

const loaded = (lang?: string | null) => {
  const view = framed(lang);
  const frame = view.container.querySelector("iframe") as HTMLIFrameElement;
  const page = frame.contentDocument as Document;
  page.body.innerHTML = '<div class="page"></div>';
  act(() => {
    frame.dispatchEvent(new Event("load"));
  });
  return { view, page };
};

describe("the language a frame's page is written in", () => {
  it("takes the document's own language", () => {
    const { page } = loaded("ko");
    expect(page.documentElement.lang).toBe("ko");
  });

  it("follows the document's language when it changes", () => {
    const { view, page } = loaded("ko");
    view.rerender(
      <Frame
        html=""
        turn={0}
        label="page"
        tall={false}
        hidden={false}
        lang="ja"
        reach={() => ({}) as Reaching}
        onReady={() => {}}
      />,
    );
    expect(page.documentElement.lang).toBe("ja");
  });

  it("falls back to the window's language when the document has none", () => {
    document.documentElement.lang = "es";
    const { page } = loaded(null);
    expect(page.documentElement.lang).toBe("es");
  });
});

describe("a frame left for the next document, whose root is not there yet", () => {
  const props = (shaping: boolean) => (
    <Frame
      html=""
      turn={0}
      label="page"
      tall={false}
      hidden={false}
      shaping={shaping}
      reach={() => ({}) as Reaching}
      onReady={() => {}}
    />
  );

  it("takes the shaping mark without throwing, and wears the next one once the root comes", () => {
    const view = render(props(false));
    const frame = view.container.querySelector("iframe") as HTMLIFrameElement;
    const page = frame.contentDocument as Document;
    const root = page.documentElement;
    Object.defineProperty(page, "documentElement", { configurable: true, get: () => null });
    try {
      expect(() => view.rerender(props(true))).not.toThrow();
    } finally {
      delete (page as { documentElement?: unknown }).documentElement;
    }
    expect(page.documentElement).toBe(root);
    view.rerender(props(false));
    view.rerender(props(true));
    expect(root.classList.contains("shaping")).toBe(true);
  });
});
