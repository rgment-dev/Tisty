// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface DeviceFindProgramsArgs {
  /** The bare names of the programs, each among those its permission names in the manifest. */
  readonly names: readonly string[];
}

export interface DeviceRecordArgs {
  /** What to record. */
  readonly kind: Recorded;
  /** The most seconds of sound. Left out, until the person stops it, up to an hour. */
  readonly seconds?: number;
}

/** A program the plugin asked about. */
export interface DeviceProgram {
  /** Whether it is on this computer. */
  readonly found: boolean;
  /** Its name, as the plugin said it. */
  readonly name: string;
}

/** One page of a list that can be read to its end. */
export interface ListOfDeviceProgram {
  /** What this page holds. */
  readonly items: readonly DeviceProgram[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** What to record. */
export type Recorded =
  /** Sound, from the microphone. */
  | "sound"
  /** One photo, from the camera. */
  | "photo";
