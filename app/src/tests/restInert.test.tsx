import { act, cleanup, render, screen } from "@testing-library/react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { afterEach, describe, expect, it } from "vitest";
import { useRestInert } from "../ui/restInert";

function Cover({ shown, mark, later = true }: { shown: boolean; mark: string; later?: boolean }) {
  useRestInert(shown, `[${mark}]`, later);
  return shown ? createPortal(<div {...{ [mark]: "" }}>{mark}</div>, document.body) : null;
}

const told = { show: (_shown: boolean): void => undefined };
function Told() {
  const [shown, setShown] = useState(true);
  told.show = setShown;
  return <Cover shown={shown} mark="data-one" />;
}

const added: Element[] = [];
const onPage = (markup: string) => {
  const one = document.createElement("div");
  one.innerHTML = markup;
  const node = one.firstElementChild as HTMLElement;
  document.body.append(node);
  added.push(node);
  return node;
};
const tick = () => act(async () => undefined);
const inert = (one: Element) => one.closest("[inert]") !== null;

afterEach(() => {
  cleanup();
  for (const one of added.splice(0)) one.remove();
});

describe("what lies under a question of Tisty's is at rest", () => {
  it("leaves the page alone while nothing is shown", () => {
    const page = onPage("<p>page</p>");
    render(<Cover shown={false} mark="data-one" />);
    expect(inert(page)).toBe(false);
  });

  it("rests everything but its own, and wakes it when it closes", () => {
    const page = onPage("<p>page</p>");
    const view = render(<Cover shown mark="data-one" />);
    expect(inert(page)).toBe(true);
    expect(inert(view.container)).toBe(true);
    expect(inert(screen.getByText("data-one"))).toBe(false);
    view.rerender(<Cover shown={false} mark="data-one" />);
    expect(inert(page)).toBe(false);
    expect(inert(view.container)).toBe(false);
  });

  it("wakes the page when it is taken away whole", () => {
    const page = onPage("<p>page</p>");
    render(<Cover shown mark="data-one" />).unmount();
    expect(inert(page)).toBe(false);
  });

  it("wakes the page when it closes by itself, with nobody pressing anything", async () => {
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    const page = onPage("<p>page</p>");
    render(<Told />);
    expect(inert(page)).toBe(true);
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      told.show(false);
      await new Promise((done) => setTimeout(done, 50));
      expect(document.querySelector("[data-one]")).toBeNull();
      expect(inert(page)).toBe(false);
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = true;
    }
  });

  it("rests what is added later too, and wakes it after", async () => {
    const view = render(<Cover shown mark="data-one" />);
    const late = onPage("<p>late</p>");
    await tick();
    expect(inert(late)).toBe(true);
    view.rerender(<Cover shown={false} mark="data-one" />);
    expect(inert(late)).toBe(false);
  });

  it("leaves alone what is added later when it may open something beside it", async () => {
    render(<Cover shown mark="data-one" later={false} />);
    const late = onPage("<p>late</p>");
    await tick();
    expect(inert(late)).toBe(false);
  });

  it("keeps the window's own buttons and the running scripts live", async () => {
    const shell = onPage(
      '<main><div data-chrome=""><button>close</button></div><section>task</section></main>',
    );
    const running = onPage('<div data-plugin-running="">stop</div>');
    render(<Cover shown mark="data-one" />);
    expect(inert(screen.getByText("close"))).toBe(false);
    expect(inert(running)).toBe(false);
    expect(inert(screen.getByText("task"))).toBe(true);
    const late = document.createElement("aside");
    shell.append(late);
    await tick();
    expect(inert(late)).toBe(true);
  });

  it("leaves inert what was inert before it came", () => {
    const already = onPage('<p inert="">already</p>');
    render(<Cover shown mark="data-one" />).unmount();
    expect(already.hasAttribute("inert")).toBe(true);
  });

  it.each(["data-one", "data-two"])(
    "does not wake what another still covers when %s closes first",
    (first) => {
      const page = onPage("<p>page</p>");
      const one = render(<Cover shown mark="data-one" />);
      const two = render(<Cover shown mark="data-two" />);
      const [gone, left] = first === "data-one" ? [one, two] : [two, one];
      gone.unmount();
      expect(inert(page)).toBe(true);
      left.unmount();
      expect(inert(page)).toBe(false);
    },
  );
});
