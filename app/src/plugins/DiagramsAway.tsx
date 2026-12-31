import { MERMAID } from "./kept/offered";
import { useHosted } from "./kept/opened";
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
  // Whoever draws them, though in a closed document it leaves them as code.
  const drawn = !loaded || pages(plugins).has(MERMAID);
  return <PluginMissing undrawn={drawn || !holds() ? null : "diagrams"} className={className} />;
}
