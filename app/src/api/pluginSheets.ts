import { invoke } from "@tauri-apps/api/core";
import type { SheetChangedArgs } from "tisty-api";

export interface Mounted {
  readonly plugin: string;
  readonly kind: string;
  readonly entry: string;
  readonly layout: "own" | "days";
  readonly sheet: SheetChangedArgs;
}

export interface SheetWay {
  readonly kind: string;
  readonly plugin?: string;
  readonly plain: boolean;
  readonly others: readonly string[];
  readonly fresh: readonly string[];
}

export const pluginSheet = (file: string): Promise<Mounted | null> =>
  invoke("plugin_sheet", { file });

export interface Rowed {
  readonly kind: string;
  readonly plugin: string;
}

export const pluginSheetRows = (): Promise<Rowed[]> => invoke("plugin_sheet_rows");

export const pluginSheetBegun = (kind: string, title: string): Promise<string> =>
  invoke("plugin_sheet_begun", { kind, title });

export const pluginSheetWays = (): Promise<SheetWay[]> => invoke("plugin_sheet_ways");

export const pluginSheetChoose = (kind: string, plugin: string | null): Promise<SheetWay[]> =>
  invoke("plugin_sheet_choose", { kind, plugin });

export const pluginSheetTold = (kind: string): Promise<void> =>
  invoke("plugin_sheet_told", { kind });
