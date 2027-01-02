import { afterEach, describe, expect, it, vi } from "vitest";
import { mountPlugin } from "../plugins/running/frame";

const wiring = () => ({ methods: {}, grants: new Map() });

afterEach(() => {
  document.body.replaceChildren();
});

const mounted = (more: { near?: string; beside?: () => string | undefined }) => {
  const into = document.createElement("div");
  document.body.append(into);
  const plugin = mountPlugin(into, { id: "abc", page: "view", ...more }, wiring());
  const post = vi
    .spyOn(plugin.frame.contentWindow as Window, "postMessage")
    .mockImplementation(() => {});
  return {
    plugin,
    load: () => {
      plugin.frame.dispatchEvent(new Event("load"));
      return post.mock.calls[0][0] as Record<string, unknown>;
    },
  };
};

describe("the hello of a view that stands beside", () => {
  it("says it is beside and brings what is near at the moment the page loads", () => {
    let near = "a";
    const beside = vi.fn(() => near);
    const { plugin, load } = mounted({ beside });
    expect(beside).not.toHaveBeenCalled();
    expect(plugin.loaded).toBe(false);
    near = "b";

    const hello = load();

    expect(hello).toMatchObject({ kind: "hello", beside: true, near: "b" });
    expect(plugin.loaded).toBe(true);
  });

  it("says it is beside with no near when there is nothing it may know of", () => {
    const hello = mounted({ beside: () => undefined }).load();

    expect(hello.beside).toBe(true);
    expect("near" in hello).toBe(false);
  });

  it("says nothing of beside for a view in front", () => {
    const hello = mounted({ near: "a" }).load();

    expect(hello.near).toBe("a");
    expect("beside" in hello).toBe(false);
  });
});
