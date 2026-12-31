import { t } from "../../../locales";
import { off } from "../../../ui/Rows";

interface Props {
  readonly title: string;
  readonly value: string;
  readonly offered: readonly { readonly id: string; readonly name: string }[];
  /** Without it, nobody is not one to choose. */
  readonly nobody: boolean;
  /** What to know of the one that draws now. */
  readonly note?: string | undefined;
  readonly working: boolean;
  readonly onPick: (id: string | null) => void;
}

/** One kind of block, and which of the plugins that may draw it does. */
export default function DrawerRow({ title, value, offered, nobody, note, working, onPick }: Props) {
  return (
    <div className="flex items-center gap-4 border-b border-hair py-2.5">
      <div className="min-w-0 flex-1">
        <p className="text-[13px] font-medium">{title}</p>
        <p className="mt-0.5 text-[12.5px] leading-snug text-faint">{t("pluginMermaidWhy")}</p>
        {note && <p className="mt-0.5 text-[12.5px] leading-snug text-soft">{note}</p>}
      </div>
      <select
        aria-label={title}
        value={value}
        disabled={working}
        onChange={(e) => onPick(e.target.value || null)}
        className={`rounded-md border border-line bg-bg px-2 py-1 text-[12.5px] ${off}`}
      >
        {nobody && <option value="">{t("pluginMermaidOwn")}</option>}
        {offered.map((one) => (
          <option key={one.id} value={one.id}>
            {one.name}
          </option>
        ))}
      </select>
    </div>
  );
}
