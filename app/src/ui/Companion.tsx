import { useCompanionRoom } from "../breadth";
import { useDesk } from "../desk";
import { official, useHosted, viewNames, viewOf } from "../plugins/host";
import PluginStage from "../plugins/PluginStage";
import SideTurn from "./SideTurn";
import { clearOfChrome } from "./WindowChrome";

/** The column of a view that stands beside what is open. It stays while the person goes from one thing to another. */
export default function Companion() {
  const { companion, setCompanion, near } = useDesk();
  const room = useCompanionRoom();
  const { plugins } = useHosted();
  if (!companion) return null;
  const { plugin, view } = companion;
  const shown = viewOf(plugins, plugin, view);
  const [title, whose] = shown ? viewNames(shown) : [];
  const shut = () => setCompanion(null);
  return (
    <div
      data-companion=""
      style={{ width: room || undefined }}
      className="side-frame relative flex min-h-0 min-w-0 flex-col bg-desk pt-[50px] pr-3 pb-3"
    >
      <div
        data-tauri-drag-region
        className={`absolute inset-x-0 top-strip-top flex h-strip items-center gap-2 pl-3 ${clearOfChrome}`}
      >
        <span className="pointer-events-none min-w-0 truncate text-[12.5px] font-semibold text-ink">
          {title}
        </span>
        {whose && shown && !official(shown.plugin) && (
          <span className="pointer-events-none min-w-0 shrink-[99] truncate text-[11.5px] text-faint">
            {whose}
          </span>
        )}
        <span className="w-8 shrink-0" />
      </div>
      <SideTurn does="shut" onTurn={shut} />
      <div className="side-block min-h-0 flex-1 overflow-hidden rounded-[10px]">
        <PluginStage
          key={`${plugin}/${view}`}
          plugin={plugin}
          view={view}
          near={near}
          beside
          onGone={shut}
        />
      </div>
    </div>
  );
}
