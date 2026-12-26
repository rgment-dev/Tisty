import type { Mermaid } from "mermaid";

type Look = {
  readonly sheet: string;
  readonly ink: string;
  readonly soft: string;
  readonly line: string;
  readonly hover: string;
  readonly panel: string;
  readonly desk: string;
  readonly accent: string;
  readonly onAccent: string;
  readonly slices: readonly string[];
};

const HUES = ["#3fae9a", "#e09a30", "#9a6fe0", "#e0648c", "#4a94e8"];

// The palette the Diagrams plugin draws with, its veils laid flat over the sheet, so the guide looks the same with it and without it.
const LOOKS: Record<"light" | "dark", Look> = {
  light: {
    sheet: "#ffffff",
    ink: "#1d1d1f",
    soft: "#57575c",
    line: "#d6d6d6",
    hover: "#f6f6f6",
    panel: "#fbfbfd",
    desk: "#eceef1",
    accent: "#0060e3",
    onAccent: "#ffffff",
    slices: ["#2f6fd6", "#c25410", "#1d8556", "#c93558", "#7052d1", "#a06600"],
  },
  dark: {
    sheet: "#232326",
    ink: "#f2f2f7",
    soft: "#adadb4",
    line: "#4f4f51",
    hover: "#2d2d30",
    panel: "#202022",
    desk: "#151516",
    accent: "#439bff",
    onAccent: "#141416",
    slices: ["#7cb4ff", "#ffb066", "#6fd6a0", "#ff8fa3", "#b9a2ff", "#f2d05e"],
  },
};

const numbered = (name: string, values: readonly string[], from = 0) =>
  Object.fromEntries(values.map((one, at) => [`${name}${at + from}`, one]));

const variables = (look: Look) => ({
  background: look.sheet,
  primaryColor: look.panel,
  primaryTextColor: look.ink,
  primaryBorderColor: look.line,
  secondaryColor: look.desk,
  secondaryTextColor: look.ink,
  secondaryBorderColor: look.line,
  tertiaryColor: look.hover,
  tertiaryTextColor: look.ink,
  tertiaryBorderColor: look.line,
  lineColor: look.accent,
  textColor: look.ink,
  titleColor: look.ink,
  edgeLabelBackground: look.desk,
  clusterBkg: look.hover,
  clusterBorder: look.line,
  ...numbered("pie", look.slices, 1),
  pieSectionTextColor: look.onAccent,
  pieStrokeColor: look.sheet,
  pieOuterStrokeColor: look.sheet,
  pieOuterStrokeWidth: "0",
  pieOpacity: "1",
  pieTitleTextColor: look.ink,
  pieLegendTextColor: look.ink,
  taskBkgColor: look.accent,
  taskBorderColor: look.accent,
  taskTextColor: look.onAccent,
  taskTextLightColor: look.onAccent,
  taskTextDarkColor: look.ink,
  taskTextOutsideColor: look.ink,
  sectionBkgColor: look.hover,
  altSectionBkgColor: look.sheet,
  sectionBkgColor2: look.hover,
  gridColor: look.line,
  ...numbered("cScale", Array(12).fill(look.panel)),
  ...numbered("cScaleLabel", Array(12).fill(look.ink)),
  ...numbered("fillType", Array(8).fill(look.panel)),
  ...numbered("git", look.slices),
  ...numbered("gitBranchLabel", Array(6).fill(look.onAccent)),
  rowOdd: look.panel,
  rowEven: look.panel,
  commitLabelColor: look.soft,
  commitLabelBackground: look.sheet,
  quadrant1Fill: look.hover,
  quadrant2Fill: look.panel,
  quadrant3Fill: look.hover,
  quadrant4Fill: look.panel,
  quadrantPointFill: look.accent,
  quadrantPointTextFill: look.ink,
  quadrantInternalBorderStrokeFill: look.line,
  quadrantExternalBorderStrokeFill: look.line,
  xyChart: {
    backgroundColor: look.sheet,
    titleColor: look.ink,
    xAxisLabelColor: look.soft,
    xAxisTitleColor: look.soft,
    xAxisTickColor: look.line,
    xAxisLineColor: look.line,
    yAxisLabelColor: look.soft,
    yAxisTitleColor: look.soft,
    yAxisTickColor: look.line,
    yAxisLineColor: look.line,
    plotColorPalette: look.slices.join(","),
    dataLabelColor: look.onAccent,
  },
});

export const settingsOf = (
  dark: boolean,
  fontFamily: string,
): Parameters<Mermaid["initialize"]>[0] => {
  const look = LOOKS[dark ? "dark" : "light"];
  return {
    startOnLoad: false,
    output: { cssVariables: false },
    securityLevel: "strict",
    suppressErrorRendering: true,
    deterministicIds: true,
    theme: "base",
    darkMode: dark,
    themeVariables: variables(look),
    fontFamily,
    htmlLabels: false,
    flowchart: { htmlLabels: false, nodeSpacing: 24, rankSpacing: 40 },
    er: { nodeSpacing: 32, rankSpacing: 76, fontSize: 13, entityPadding: 10, minEntityHeight: 40 },
    journey: { actorColours: [...HUES] },
    gantt: { useWidth: 784, fontSize: 13, sectionFontSize: 13, axisFormat: "%m-%d" },
    kanban: { sectionWidth: 208 },
  } as Parameters<Mermaid["initialize"]>[0];
};

/** A schema that names no direction goes across, as the plugin lays it out; stacked it is taller than the page it is on. */
export const laidAcross = (source: string): string =>
  /^\s*direction\b/m.test(source) ? source : source.replace(/^(\s*erDiagram)\b.*$/m, "$1\n  direction LR");

/** What a theme cannot say, in rules that win over the drawing's own. */
export const rulesOf = (dark: boolean): string => {
  const look = LOOKS[dark ? "dark" : "light"];
  const branches = HUES.map(
    (hue, at) => `
    .mindmap-node.section-${at} .node-bkg { stroke: ${hue} !important; }
    .section-edge-${at} { stroke: ${hue} !important; }
    .timeline-node.section-${at - 1} .node-bkg { stroke: ${hue} !important; }`,
  ).join("");
  return `
    .edge path, .transition path, path.edge { stroke-width: 1.6px !important; }
    .edgeLabel rect { fill: ${look.desk} !important; stroke: ${look.accent} !important; stroke-width: 1px !important; opacity: 1 !important; }
    .edgeLabel text, .edgeLabel tspan { fill: ${look.accent} !important; }
    .cluster rect { fill: ${look.hover} !important; stroke: ${look.line} !important; stroke-dasharray: 5 4 !important; }
    .cluster-label text, .cluster-label tspan, text.cluster-label { fill: ${look.soft} !important; font-weight: 600 !important; }
    :is(.row-rect-odd, .row-rect-even) :not(text, tspan, g) { fill: ${look.panel} !important; stroke: ${look.line} !important; }
    .marker circle { fill: ${look.sheet} !important; }
    .extension { fill: ${look.sheet} !important; }
    .messageLine0, .messageLine1 { stroke: ${look.accent} !important; stroke-width: 1.6px !important; }
    .arrowhead { fill: ${look.accent} !important; stroke: ${look.accent} !important; }
    .task-line, .activity-line, .lineWrapper line { stroke: ${look.accent} !important; }
    .mindmap-node .node-bkg { fill: ${look.panel} !important; stroke-width: 1px !important; }
    .mindmap-node line { stroke: none !important; }
    .mindmap-node text { fill: ${look.ink} !important; }
    .mindmap-node.section-root .node-bkg { fill: ${look.accent} !important; stroke: none !important; }
    .mindmap-node.section-root text { fill: ${look.onAccent} !important; font-weight: 600 !important; }
    .mindmap-edges path { stroke-width: 2px !important; }
    .timeline-node .node-bkg { fill: ${look.panel} !important; stroke-width: 1px !important; }
    .timeline-node line { stroke: none !important; }
    .timeline-node text { fill: ${look.ink} !important; }
    .cluster .basic, .items .basic { fill: ${look.panel} !important; stroke: ${look.line} !important; }${branches}`;
};

/** Labels as pills and groups with round corners, which only an attribute says in a picture that keeps no style. */
export const reshaped = (live: SVGElement): void => {
  for (const one of live.querySelectorAll<SVGRectElement>(".edgeLabel rect")) {
    const { width, height } = one.getBBox();
    if (!width || !height) continue;
    const round = String(Math.min(height / 2, 11));
    one.setAttribute("rx", round);
    one.setAttribute("ry", round);
  }
  for (const one of live.querySelectorAll(".cluster > rect")) {
    one.setAttribute("rx", "10");
    one.setAttribute("ry", "10");
  }
};
