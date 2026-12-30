import PathSaid from "./PathSaid";
import { plainToSee } from "./unseen";

const folderOf = (at: string): string | undefined => at.split(/[\\/]/).pop();

/** A place by what it is called and where it is. The name may be the plugin's word, so it never goes without the path. */
export default function PlaceSaid({ title, at }: { title: string; at: string }) {
  return (
    <>
      {title !== folderOf(at) && (
        <span className="block overflow-hidden font-medium [overflow-wrap:anywhere]">
          <bdi>{plainToSee(title)}</bdi>
        </span>
      )}
      <PathSaid at={at} />
    </>
  );
}
