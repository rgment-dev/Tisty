import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";

// Two dialogs of Tisty may be up at once, and the first to close must not wake what the other still covers.
const holds = new Map<Element, number>();

function hold(one: Element) {
  const held = holds.get(one) ?? 0;
  if (held === 0) one.setAttribute("inert", "");
  holds.set(one, held + 1);
}

function letGo(one: Element) {
  const held = (holds.get(one) ?? 0) - 1;
  if (held > 0) return void holds.set(one, held);
  holds.delete(one);
  one.removeAttribute("inert");
}

function restOf(page: Element, leftOut: string): Element[] {
  return Array.from(page.children).flatMap((one) => {
    if (one.matches(leftOut) || (one.matches("[inert]") && !holds.has(one))) return [];
    return one.querySelector("[data-chrome]") ? restOf(one, leftOut) : [one];
  });
}

const CHROME = "[data-plugin-running], [data-chrome]";

// A plugin's frame can call for the focus at any time; inert, neither it nor anything else under the question takes it.
// `later`: what comes up after it goes under too, for a dialog that opens nothing of its own beside it.
export function useRestInert(shown: boolean, own: string, later = false) {
  const rest: RefObject<Set<Element>> = useRef(new Set<Element>());
  const watch = useRef<MutationObserver>(undefined);
  // After the dialog took note of where the focus was, and lifted before it gives it back.
  useEffect(() => {
    if (!shown) return;
    const cover = () => {
      for (const one of restOf(document.body, `${own}, ${CHROME}`)) {
        if (rest.current.has(one)) continue;
        rest.current.add(one);
        hold(one);
      }
    };
    cover();
    if (!later) return;
    watch.current = new MutationObserver(cover);
    watch.current.observe(document.body, { childList: true, subtree: true });
  }, [shown, own, later]);
  useLayoutEffect(
    () => () => {
      // Before the dialog leaves the page: told of that, it would cover everything again and nobody would lift it.
      watch.current?.disconnect();
      for (const one of rest.current) letGo(one);
      rest.current.clear();
    },
    [shown],
  );
}

// Said on the page and not asked with :has() on the body, which restyles the whole window at every change in it.
export function useChromeOver(shown: boolean, by: "asking" | "passing" | "sending") {
  useLayoutEffect(() => {
    if (!shown) return;
    const root = document.documentElement;
    root.dataset[by] = "";
    return () => {
      delete root.dataset[by];
    };
  }, [shown, by]);
}
