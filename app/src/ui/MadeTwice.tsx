import { t } from "../locales";

interface Props {
  twins?: readonly string[];
  onTask?: (id: string) => void;
}

export default function MadeTwice({ twins, onTask }: Props) {
  return twins?.map((id) => (
    <button
      key={id}
      type="button"
      onClick={() => onTask?.(id)}
      className="mt-2 block w-full cursor-pointer truncate text-left text-[12.5px] text-accent hover:underline"
    >
      {t("alsoMadeThere")}
    </button>
  ));
}
