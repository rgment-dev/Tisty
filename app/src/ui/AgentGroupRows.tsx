import { type ButtonHTMLAttributes, useRef, useState } from "react";
import Glyph from "./Glyph";
import Menu, { type Choice } from "./Menu";
import type { Anchor } from "./menuKeys";

/// What makes a button one row of the tree: reached by the arrow keys, never a folder nor a place to drop.
export type RowOf = (key: string) => ButtonHTMLAttributes<HTMLButtonElement>;

function AddButton({
  label,
  rowKey,
  rowOf,
  onAdd,
}: Readonly<{
  label: string;
  rowKey: string;
  rowOf: RowOf;
  onAdd: (button: HTMLButtonElement) => void;
}>) {
  return (
    <button
      type="button"
      {...rowOf(rowKey)}
      onClick={(e) => onAdd(e.currentTarget)}
      aria-label={label}
      title={label}
      className="ml-auto mr-1 grid h-5 w-5 place-items-center rounded-md text-faint normal-case hover:bg-hover hover:text-ink"
    >
      <Glyph name="plus" className="h-[12px] w-[12px]" />
    </button>
  );
}

const REOPENS_MS = 200;

/// A «+» with options: straight to the only one there is, else a menu of them.
export function AddMenu({
  label,
  rowKey,
  rowOf,
  choices,
  onAdd,
}: Readonly<{
  label: string;
  rowKey: string;
  rowOf: RowOf;
  choices: Choice[];
  onAdd?: () => void;
}>) {
  const [at, setAt] = useState<Anchor | null>(null);
  const shutAt = useRef(Number.NEGATIVE_INFINITY);
  const open = (button: HTMLElement) => {
    if (choices.length < 2) return (choices[0]?.onPick ?? onAdd)?.();
    if (performance.now() - shutAt.current < REOPENS_MS) return;
    const box = button.getBoundingClientRect();
    setAt((was) => (was ? null : { x: box.left, y: box.bottom + 4, top: box.top }));
  };
  return (
    <>
      <AddButton label={label} rowKey={rowKey} rowOf={rowOf} onAdd={open} />
      {at && (
        <Menu
          at={at}
          choices={choices}
          label={label}
          onClose={() => {
            shutAt.current = performance.now();
            setAt(null);
          }}
        />
      )}
    </>
  );
}

export function AgentHeading({
  named,
  note,
  depth,
  step,
}: Readonly<{ named: string; note?: string; depth: number; step: number }>) {
  return (
    <li
      className="flex items-baseline gap-1.5 py-0.5 pr-2 text-[12.5px] text-soft"
      style={{ paddingLeft: `${8 + depth * step + 4}px` }}
    >
      <span className="truncate">{named}</span>
      {note && <span className="ml-auto shrink-0 pl-2 text-[11.5px] text-faint">{note}</span>}
    </li>
  );
}
