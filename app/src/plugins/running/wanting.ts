import { onTold, tellWindows } from "../../api/events";
import { pluginCaptures } from "../../api/plugins";
import { type CaptureMode, modesOf } from "../kept/captures";

// Past what the main window takes to open the plugins anew.
export const OPENS_WITHIN_MS = 10_000;

const now = async (mode: CaptureMode) => {
  const all = await pluginCaptures();
  const modes = modesOf(all);
  const open = all.some((one) => one.plugin === mode.plugin && one.open);
  return { modes, takes: open && modes.some((one) => one.key === mode.key) };
};

/** The modes there are once the main window tried to have this one open, asked only when it is not open already. */
export const openedFor = async (mode: CaptureMode): Promise<readonly CaptureMode[]> => {
  const before = await now(mode);
  if (before.takes) return before.modes;
  let tried = () => {};
  const answered = new Promise<void>((done) => {
    tried = done;
  });
  const timer = setTimeout(tried, OPENS_WITHIN_MS);
  const heard = await onTold("pluginTried", ({ payload }) => {
    if (payload === mode.plugin) tried();
  });
  try {
    await tellWindows("pluginWanted", mode.plugin);
    await answered;
  } finally {
    clearTimeout(timer);
    heard();
  }
  const after = await now(mode);
  if (!after.takes) throw { code: "captureShut", name: mode.name };
  return after.modes;
};
