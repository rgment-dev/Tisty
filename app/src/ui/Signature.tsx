import type { Signing } from "../crediting";
import { byAnother, byPlugin, hostedOn, signedBy, signedByAnAgent, wroteWhere } from "../who";

interface Props {
  by: string | undefined;
  via: string | undefined | null;
  signing: Signing;
  lead?: string;
  className?: string;
  tone?: string;
}

export default function Signature({
  by,
  via,
  signing,
  lead,
  className = "",
  tone = "text-hue-teal",
}: Props) {
  if (!byAnother(by, via)) return null;
  const where = wroteWhere(by, via);
  return (
    <span
      className={`${tone} ${className}`}
      title={signing === "named" ? hostedOn(by, via) : where}
    >
      {lead}
      {signing === "mark" ? (
        <span role="img" aria-label={where}>
          ◆
        </span>
      ) : signing === "named" || byPlugin(via) ? (
        signedBy(by, via)
      ) : (
        signedByAnAgent(by)
      )}
    </span>
  );
}
