import { callToken, type HandAt, pluginCall, pluginCancel } from "../../api/plugins";
import { PAGE_GONE } from "./method";
import { writes } from "./methodPermissions";
import { refused } from "./refusal";

/** What Rust answers to a call, as it says it: whoever asks for one the window finishes does that itself. */
export function called(
  plugin: string,
  name: string,
  args: unknown,
  signal?: AbortSignal,
  hand?: HandAt,
  page?: string,
): Promise<unknown> {
  const call = callToken();
  const stop = () => {
    // What was asked to be written before the person left the page is still theirs; Rust ends it if the plugin itself goes.
    if (signal?.reason === PAGE_GONE && writes(name)) return;
    void pluginCancel(plugin, call).catch(() => undefined);
  };
  signal?.addEventListener("abort", stop, { once: true });
  const from: [hand?: HandAt, page?: string] = page ? [hand, page] : hand ? [hand] : [];
  return pluginCall(plugin, name, args, call, ...from)
    .catch(refused)
    .finally(() => signal?.removeEventListener("abort", stop));
}
