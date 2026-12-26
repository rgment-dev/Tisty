import { MERMAID, useHosted } from "./host";
import { lentAnywhere } from "./lending";
import PluginMissing from "./PluginMissing";
import { pages } from "./pictures";

/** Over words with a diagram left as its code, why the plugin that would draw it is shut. */
export default function DiagramsAway({
  holds,
  className,
}: {
  readonly holds: () => boolean;
  readonly className?: string;
}) {
  const { plugins, loaded } = useHosted();
  const drawn = !loaded || pages(lentAnywhere(plugins)).has(MERMAID);
  return <PluginMissing undrawn={drawn || !holds() ? null : "diagrams"} className={className} />;
}
