import type { OpenPlugin } from "../../api/pluginOpened";
import type { Waiting } from "../bridge";
import { shown } from "../methods";

const ASKED_WITHIN_MS = 86_400_000;

/** How long a read may take, and how it waits, when the person may be asked about a password in it. */
export const passing = ({ granted }: OpenPlugin, otherwise?: number) => {
  const asks = granted.includes("secrets.pass");
  return {
    within: asks ? ASKED_WITHIN_MS : otherwise,
    waited: <T>(read: Promise<T>, waiting?: Waiting): Promise<T> =>
      asks && waiting ? shown(read, waiting) : read,
  };
};
