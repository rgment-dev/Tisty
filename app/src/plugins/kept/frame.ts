import type { Bridge } from "./bridge";

export interface PluginFrame {
  readonly frame: HTMLIFrameElement;
  readonly bridge: Bridge;
  // Whether its page finished loading.
  readonly loaded: boolean;
  stop(): void;
}
