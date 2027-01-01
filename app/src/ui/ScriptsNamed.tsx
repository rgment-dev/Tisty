import type { ScriptNamed } from "../api/clashes";
import { fill } from "../locales";
import { plainToSee } from "./unseen";

const SAID = {
  holds: "mirrorScript",
  missing: "mirrorScriptMissing",
  lapsed: "mirrorScriptLapsed",
  stopped: "mirrorScriptStopped",
} as const;

export const scriptSaid = ({ name, line, yes }: ScriptNamed) =>
  fill(SAID[yes], [name, line ?? []].flat().map(plainToSee).join(" · "));

/** The scripts a file would call, each by the name the person approved it with. */
export default function ScriptsNamed({ scripts }: Readonly<{ scripts: readonly ScriptNamed[] }>) {
  return scripts.map((one) => (
    <span
      key={`${one.name}:${one.line}`}
      className={`mt-1 block ${one.yes === "holds" ? "text-ink" : "text-hue-amber"}`}
    >
      {scriptSaid(one)}
    </span>
  ));
}
