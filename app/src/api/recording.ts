import { invoke } from "@tauri-apps/api/core";

export type RecordKind = "sound" | "photo";

export interface RecordAsked {
  readonly who: string;
  readonly kind: RecordKind;
  readonly seconds: number;
}

export type RecordTrouble = "barred" | "absent" | "failed";

export const recordingAsked = (): Promise<RecordAsked> => invoke("recording_asked");

export const recordingEnded = (how: RecordTrouble | "declined"): Promise<void> =>
  invoke("recording_ended", { how });

export const recordingTaken = (bytes: Uint8Array): Promise<void> =>
  invoke("recording_taken", bytes);
