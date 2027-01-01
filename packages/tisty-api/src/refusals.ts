// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  AbsentData,
  CauseData,
  ChangedData,
  FullData,
  InvalidData,
  LacksData,
  LaterData,
  SaidData,
  UnfitData,
} from "./shapes";

export interface RefusalData {
  readonly absent: AbsentData | SaidData;
  readonly "agents-off": SaidData;
  readonly barred: (LacksData & SaidData) | SaidData;
  readonly behind: SaidData;
  readonly busy: LaterData | SaidData;
  readonly changed: (ChangedData & SaidData) | SaidData;
  readonly declined: SaidData;
  readonly denied: LacksData & SaidData;
  readonly failed: SaidData;
  readonly full: FullData | SaidData;
  readonly invalid: (InvalidData & SaidData) | SaidData;
  readonly locked: SaidData;
  readonly malformed: SaidData;
  readonly missing: SaidData;
  readonly "not-running": SaidData;
  readonly off: SaidData;
  readonly stopped: SaidData;
  readonly timeout: SaidData;
  readonly "too-big": SaidData;
  readonly unapproved: SaidData;
  readonly unfit: (CauseData & SaidData) | UnfitData;
  readonly unknown: SaidData;
  readonly unreadable: SaidData;
}
