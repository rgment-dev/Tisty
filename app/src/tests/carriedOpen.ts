import type { PluginRow } from "tisty-api";
import type { Asked, Kept, Row } from "../api/pluginKeeping";
import type { OpenPlugin } from "../api/pluginOpened";
import { setOpen } from "../plugins/host";
import { setRows } from "../plugins/rows";
import { diagramsOpen } from "./diagramsOpen";

const ROWS: Readonly<Record<string, PluginRow>> = {
  diary: { title: "Diary", icon: "book-heart" },
  ideas: { title: "Ideas", icon: "idea" },
};

export const sheetsOpen = (
  id: string,
  kind: string,
  more: Partial<OpenPlugin> = {},
): OpenPlugin => ({
  id,
  name: id,
  granted: ["ui.sheets-others"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    sheets: [
      { kind, entry: "sheet.html", layout: kind === "diary" ? "days" : "own", row: ROWS[kind] },
    ],
  },
  ...more,
});

export const diaryOpen = sheetsOpen("diary", "diary");

export const ideasOpen = sheetsOpen("ideas", "ideas", {
  granted: ["ui.sheets-others", "ui.capture"],
  contributes: {
    ...sheetsOpen("ideas", "ideas").contributes,
    captures: [
      {
        id: "idea",
        title: "Idea",
        icon: "pencil",
        hint: "Jot down",
        to: "Ideas",
        most: 140,
        shortcut: true,
      },
    ],
  },
});

export const openCarriers = (...more: OpenPlugin[]) => {
  setOpen([diaryOpen, ideasOpen, ...more]);
  setRows([
    { kind: "diary", plugin: "diary" },
    { kind: "ideas", plugin: "ideas" },
  ]);
};

export const openDiagrams = () => setOpen([diagramsOpen]);

export const askedFor = (id: string, reach: Asked["reach"] = "everything"): Asked => ({
  key: id,
  id,
  required: true,
  class: "medium",
  changesTisty: false,
  reach,
  chosen: null,
  within: null,
  why: null,
});

/** One installed that stopped, so something keeps it shut and it can be turned on again. */
export const keptStopped = (
  id: string,
  row: Partial<Row> = {},
  drawing: OpenPlugin | null = null,
): Kept => ({
  row: {
    id,
    name: id,
    version: "1.0.0",
    provenance: "reviewed",
    official: false,
    standing: "ready",
    why: null,
    about: null,
    repository: null,
    failed: false,
    stopped: true,
    turnedOff: false,
    granted: [],
    off: [],
    ...row,
  },
  paused: null,
  package: drawing,
});
