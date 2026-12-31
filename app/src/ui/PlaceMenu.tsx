import Menu, { type Choice } from "./Menu";
import type { Anchor } from "./menuKeys";
import PathSaid from "./PathSaid";

// Room for a folder in two or three lines, however long it is.
const WIDE = 260;

interface Props {
  readonly at: Anchor;
  /** Where it is, whole. */
  readonly path: string;
  readonly choices: Choice[];
  readonly onClose: () => void;
}

/** What a card asks with `card.openMenu`: what the person may do with one place. */
export default function PlaceMenu({ at, path, choices, onClose }: Props) {
  return (
    <Menu
      at={at}
      label={path}
      foot={
        <span className="text-[11.5px]">
          <PathSaid at={path} />
        </span>
      }
      wide={WIDE}
      choices={choices}
      onClose={onClose}
    />
  );
}
