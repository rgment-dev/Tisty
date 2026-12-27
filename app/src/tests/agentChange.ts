import type { AgentChange } from "../changeSettling";

export const change = (more: Partial<AgentChange> = {}): AgentChange => ({
  kind: "proposal",
  file: "a3f1-0009",
  title: "Reglas",
  print: "q1",
  over: "p1",
  locked: false,
  lines: [
    { side: "tisty", text: "Tests first." },
    { side: "file", text: "Tests always." },
  ],
  more: false,
  bare: null,
  against: null,
  signals: [],
  retimed: null,
  via: "Claude Code",
  at: "2026-11-19T10:42:00Z",
  stale: false,
  unfit: null,
  hand: null,
  approved: null,
  registers: null,
  unregistered: null,
  ...more,
});
