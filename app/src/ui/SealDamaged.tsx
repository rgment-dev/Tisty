import { useEffect, useState } from "react";
import { type DamagedFile, type SealShown, sealingDamaged } from "../core";
import { fill, perCount } from "../locales";

export const DamagedFiles = ({ files }: Readonly<{ files: DamagedFile[] }>) => (
  <ul className="mt-2 flex max-h-40 flex-col gap-1 overflow-y-auto text-[12.5px]">
    {files.map((one) => (
      <li key={one.at} className="min-w-0">
        <span className="block truncate">{one.name}</span>
        {one.on.length > 0 && (
          <span className="block text-[11.5px] text-soft">
            {fill("sealDamagedOn", one.on.join(", "))}
          </span>
        )}
      </li>
    ))}
  </ul>
);

// Asking lists the cloud, so a round asks again only while some file is still waited for.
export default function SealDamaged({
  shown,
  provider,
  round,
}: Readonly<{ shown: SealShown; provider: string; round?: string | null }>) {
  const [damaged, setDamaged] = useState<DamagedFile[]>([]);
  const { cloud, state, turned } = shown;
  const resting = state === "sealed" || state === "plain";
  const waited = damaged.length > 0 ? round : null;
  useEffect(() => {
    if (!resting) return;
    let stands = true;
    const hear = (said: DamagedFile[] | null) => stands && setDamaged(said ?? []);
    sealingDamaged().then(hear, () => {});
    return () => {
      stands = false;
    };
  }, [cloud, state, turned, resting, waited]);

  if (!resting || damaged.length === 0) return null;
  return (
    <div role="status" className="mt-3 border-t border-hair pt-3">
      <p className="text-[13px] font-medium">{perCount("sealDamaged", damaged.length)}</p>
      <p className="mt-0.5 text-[12.5px] leading-relaxed text-soft">
        {fill("sealDamagedWhy", provider)}
      </p>
      <DamagedFiles files={damaged} />
    </div>
  );
}
