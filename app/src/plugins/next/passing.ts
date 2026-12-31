import type { OpenPlugin } from "../../api/pluginOpened";
import type { Method, Waiting } from "../kept/method";
import { shown } from "../kept/shown";

/** How long a read may take, and how it waits, when the person may be asked about a password in it. */
export const passing = ({ granted }: OpenPlugin, within?: number) => {
  const asks = granted.includes("secrets.pass");
  const time: Pick<Method, "patient" | "within"> = asks ? { patient: true } : { within };
  return {
    time,
    waited: <T>(read: Promise<T>, waiting?: Waiting): Promise<T> =>
      asks && waiting ? shown(read, waiting) : read,
  };
};
