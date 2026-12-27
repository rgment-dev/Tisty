import { docGlance } from "../citing";
import { GLANCE_AFTER } from "../ui/restTime";
import type { Place } from "./glanceDrawn";
import { aimOf } from "./glanceTickets";

const placed = (said: readonly unknown[]): Place | null => {
  const [left, top, bottom] = said;
  const shares = [left, top, bottom].every(
    (one) => typeof one === "number" && Number.isFinite(one) && one > -1 && one < 2,
  );
  return shares ? [left as number, top as number, bottom as number] : null;
};

/** Shows over a plugin's frame what a link of a document it drew leads to, while the pointer rests on it. */
export const glancesOver = (frame: HTMLIFrameElement, look = docGlance) => {
  let opening: ReturnType<typeof setTimeout> | undefined;
  let shown: HTMLElement | undefined;
  let asked = 0;
  // The page is not told that the pointer left it for the window, which hears it over something else.
  const elsewhere = ({ target }: Event) => {
    if (target !== frame) shut();
  };
  const shut = () => {
    asked += 1;
    frame.ownerDocument.removeEventListener("mousemove", elsewhere, true);
    clearTimeout(opening);
    shown?.remove();
    shown = undefined;
  };
  const rests = ([ticket, ...place]: readonly unknown[]) => {
    shut();
    const aimed = typeof ticket === "string" ? aimOf(ticket) : undefined;
    const at = placed(place);
    if (!aimed || !at) return;
    const mine = asked;
    frame.ownerDocument.addEventListener("mousemove", elsewhere, true);
    opening = setTimeout(() => {
      look(aimed.file, aimed.heading)
        .then(async (said) => {
          const { glanceDrawn } = await import("./glanceDrawn");
          if (mine === asked && frame.isConnected) shown = glanceDrawn(frame, said, at);
        })
        .catch(() => undefined);
    }, GLANCE_AFTER);
  };
  return { rests, shut };
};
