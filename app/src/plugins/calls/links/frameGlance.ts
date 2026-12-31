import { pluginCites } from "../../../api/plugins";
import { docGlance } from "../../../citing";
import { covered } from "../../../ui/finding";
import type { Place } from "../../../ui/glanceDrawn";
import { GLANCE_AFTER, GLANCE_STAYS } from "../../../ui/restTime";
import { aimOf } from "../../kept/glanceTickets";

const placed = (said: readonly unknown[]): Place | null => {
  const [left, top, bottom] = said.map((one) =>
    typeof one === "number" && Number.isFinite(one) ? Math.min(1, Math.max(0, one)) : null,
  );
  return left == null || top == null || bottom == null ? null : [left, top, bottom];
};

/** Shows over a plugin's frame what a link of a document it drew leads to, while the pointer rests on it. */
export const glancesOver = (frame: HTMLIFrameElement, plugin: string, look = docGlance) => {
  let opening: ReturnType<typeof setTimeout> | undefined;
  let leaving: ReturnType<typeof setTimeout> | undefined;
  let shown: HTMLElement | undefined;
  let over: string | undefined;
  let asked = 0;
  let hearing: AbortController | undefined;
  // The page is not told that the pointer left it for the window, which hears it over something else.
  const elsewhere = ({ target }: Event) => {
    if (target !== frame) shut();
  };
  const shut = () => {
    asked += 1;
    hearing?.abort();
    clearTimeout(opening);
    clearTimeout(leaving);
    leaving = undefined;
    over = undefined;
    shown?.remove();
    shown = undefined;
  };
  // It stands where the link was, so whatever moves the frame or is done in the window ends it.
  const hears = () => {
    const page = frame.ownerDocument;
    const view = page.defaultView;
    hearing = new AbortController();
    const { signal } = hearing;
    page.addEventListener("mousemove", elsewhere, { capture: true, signal });
    for (const ends of ["mousedown", "keydown", "scroll"])
      page.addEventListener(ends, shut, { capture: true, signal });
    view?.addEventListener("resize", shut, { signal });
    let measured = false;
    const sizes =
      view?.ResizeObserver &&
      new view.ResizeObserver(() => {
        if (measured) shut();
        measured = true;
      });
    sizes?.observe(frame);
    signal.addEventListener("abort", () => sizes?.disconnect());
  };
  const left = () => {
    if (!shown) return shut();
    clearTimeout(leaving);
    leaving = setTimeout(shut, GLANCE_STAYS);
  };
  /** With no word, the pointer left the link; with what is no ticket, the person did something else. */
  const rests = (said: readonly unknown[]) => {
    if (said.length === 0) return left();
    const link = said.join();
    if (leaving && link === over) {
      clearTimeout(leaving);
      leaving = undefined;
      return;
    }
    shut();
    const [ticket, ...place] = said;
    const aimed = typeof ticket === "string" ? aimOf(plugin, ticket) : undefined;
    const at = placed(place);
    if (!aimed || !at) return;
    over = link;
    const mine = asked;
    hears();
    opening = setTimeout(() => {
      pluginCites(plugin, aimed.from, aimed.to)
        .then(() => look(aimed.file, aimed.heading))
        .then(async (told) => {
          const { glanceDrawn } = await import("../../../ui/glanceDrawn");
          if (mine === asked && frame.isConnected && !covered())
            shown = glanceDrawn(frame, told, at);
        })
        .catch(() => undefined);
    }, GLANCE_AFTER);
  };
  return { rests, shut };
};
