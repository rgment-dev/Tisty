import type { ButtonHTMLAttributes, ReactNode } from "react";
import { fill, t } from "../locales";
import type { TypeRow } from "../plugins/rows";
import Glyph from "./Glyph";
import Grip from "./TreeGrip";

type At = { x: number; y: number };

const LOOKS: Readonly<Record<string, string>> = {
  diary: "diary-mark h-[14px] w-[14px]",
  ideas: "brainstorm-mark h-[14px] w-[14px]",
};

export const RowGlyph = ({ row }: { readonly row: TypeRow }) => (
  <Glyph name={row.icon} className={LOOKS[row.kind] ?? "h-[14px] w-[14px]"} />
);

interface Counted {
  readonly count?: string;
  /** What the number says, read out in its place. */
  readonly label?: string;
}

export const RowCount = ({ count, label }: Counted) =>
  count ? (
    <span
      title={label}
      className="ml-auto shrink-0 rounded-full bg-hover px-1.5 text-[10.5px] tabular-nums text-soft"
    >
      <span aria-hidden={label ? true : undefined}>{count}</span>
      {label && <span className="sr-only">{label}</span>}
    </span>
  ) : null;

interface Props {
  readonly row: TypeRow;
  readonly id: string;
  readonly button: ButtonHTMLAttributes<HTMLButtonElement>;
  readonly count?: string;
  readonly countLabel?: string;
  readonly open: boolean;
  readonly spine: number;
  readonly onTurn: () => void;
  readonly onOpen: () => void;
  readonly onMenu?: (at: At) => void;
  readonly onWalk: (by: number) => void;
  /** The documents of its type, with none of them drawn as the row itself. */
  readonly children?: ReactNode;
}

/** The row of a type with no document of its own to draw: the diary, or one not made yet, which opening it makes. */
export default function TreeTypeRow({
  row,
  id,
  button,
  count,
  countLabel,
  open,
  spine,
  onTurn,
  onOpen,
  onMenu,
  onWalk,
  children,
}: Props) {
  const mark = <RowGlyph row={row} />;
  return (
    <li className="relative">
      <div
        className="group/row relative flex items-center rounded-md has-[:focus-visible]:bg-hover"
        onContextMenu={(e) => {
          if (!onMenu) return;
          e.preventDefault();
          onMenu({ x: e.clientX, y: e.clientY });
        }}
      >
        {children ? (
          <Grip
            at={8}
            open={open}
            label={fill(open ? "hidePages" : "showPages", row.title)}
            controls={`pages-${id}`}
            onPress={onTurn}
          >
            {mark}
          </Grip>
        ) : (
          <span
            aria-hidden="true"
            className="ml-2 grid h-5 w-[18px] shrink-0 place-items-center text-faint"
          >
            {mark}
          </span>
        )}
        <button
          type="button"
          {...button}
          onKeyDown={(e) => {
            if (onMenu && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
              e.preventDefault();
              const box = e.currentTarget.getBoundingClientRect();
              return onMenu({ x: box.left + 24, y: box.bottom });
            }
            if (children && e.key === (open ? "ArrowLeft" : "ArrowRight")) {
              e.preventDefault();
              return onTurn();
            }
            if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
            e.preventDefault();
            onWalk(e.key === "ArrowDown" ? 1 : -1);
          }}
          aria-keyshortcuts={onMenu ? "Shift+F10" : undefined}
          onClick={onOpen}
          title={row.kind === "diary" ? t("diaryOpenToday") : undefined}
          className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 pl-1.5 pr-2 text-left text-[13px] text-soft hover:bg-hover"
        >
          <span className="truncate">{row.title}</span>
          <RowCount count={count} label={countLabel} />
        </button>
      </div>
      {children && open && (
        <span
          aria-hidden="true"
          className="absolute bottom-1 w-px bg-hair"
          style={{ left: `${spine}px`, top: "26px" }}
        />
      )}
      {children && open && <ul id={`pages-${id}`}>{children}</ul>}
    </li>
  );
}
