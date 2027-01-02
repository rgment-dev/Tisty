import { type ReactNode, useEffect, useState } from "react";
import {
  type FolderKept,
  type FolderPlace,
  pageOf,
  useFolderKept,
  useOpenAsked,
} from "../kept/folders";
import PluginFolder from "./PluginFolder";

interface Props {
  readonly root: FolderPlace;
  /** Its id, or null while it is not made. */
  readonly folder: string | null;
  /** What the folder shows as any other, with nobody to give it a page or when the page fails. */
  readonly otherwise: ReactNode;
  /** The folder was made while its page was open. */
  readonly onMade: (folder: string) => void;
}

type PageProps = Omit<Props, "onMade"> & { readonly kept: FolderKept };

function Page({ root, folder, otherwise, kept }: PageProps) {
  const [failed, setFailed] = useState(false);
  const asked = useOpenAsked(root);
  useEffect(() => {
    if (asked !== null) setFailed(false);
  }, [asked]);
  if (failed) return otherwise;
  return <PluginFolder root={root} kept={kept} folder={folder} onFailed={() => setFailed(true)} />;
}

/** What opens with a folder: the page of the plugin that shows it, or the folder itself. */
export default function FolderPage({ onMade, ...at }: Props) {
  const kept = useFolderKept(at.root);
  const { folder } = at;
  useEffect(() => {
    if (folder !== null) onMade(folder);
  }, [folder, onMade]);
  if (!kept?.tree.page) return at.otherwise;
  return <Page key={`${at.root} ${pageOf(kept)}`} {...at} kept={kept} />;
}
