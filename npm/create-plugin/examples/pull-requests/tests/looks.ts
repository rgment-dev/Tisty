import { eventually, type Mine } from "../sdk/simulated.mjs";

export const looked = (mine: Mine, times: number) =>
  eventually(() => mine.asked("ui.setItems").length === times, `${times} looks have ended`);

export const marks = (mine: Mine) =>
  mine
    .asked("ui.setItems")
    .map(({ args }) => (args as { items: { count: number }[] }).items[0]?.count);
