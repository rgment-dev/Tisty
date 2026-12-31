// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface DeviceRecordArgs {
  /** What to record. */
  readonly kind: Recorded;
  /** The most seconds of sound. Left out, until the person stops it, up to an hour. */
  readonly seconds?: number;
}

/** What to record. */
export type Recorded =
  /** Sound, from the microphone. */
  | "sound"
  /** One photo, from the camera. */
  | "photo";
