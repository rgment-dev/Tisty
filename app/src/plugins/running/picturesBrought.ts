import { serve } from "../../inUse";
import { pictured } from "../../previews";
import type { Gesture } from "../kept/gesture";
import type { Methods } from "../kept/method";

const PREVIEW = "links.getPreview";

/** A picture only the cloud holds comes down when the person has just pressed, one for each press. */
export const picturesBrought = (methods: Methods, gesture: Pick<Gesture, "when">): Methods => {
  const { run, ...preview } = methods[PREVIEW];
  let spent: number | undefined;
  const brings: typeof run = async (args, ...rest) => {
    const pressed = gesture.when();
    const said = await run(args, ...rest);
    const { id } = args as { id: string };
    if (said !== null || !pictured(id)) return said;
    const at = await pressed;
    if (at === undefined || at === spent || rest[0]?.aborted) return said;
    spent = at;
    const here = await serve(id).then(
      () => true,
      () => false,
    );
    return here ? run(args, ...rest) : said;
  };
  return { ...methods, [PREVIEW]: { ...preview, run: brings } };
};
