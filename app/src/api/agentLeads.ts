import { invoke } from "@tauri-apps/api/core";

/** A line Tisty put in Gemini's own file, through which it reads a file of rules. */
export interface LedLine {
  readonly line: string;
  readonly at: string;
  /** The file it names is no longer there. */
  readonly gone: boolean;
}

export const agentsLeads = (): Promise<readonly LedLine[]> => invoke("agents_leads");

/** Takes out that line alone, and gives back those left. */
export const agentsLeadOut = (line: string): Promise<readonly LedLine[]> =>
  invoke("agents_lead_out", { line });
