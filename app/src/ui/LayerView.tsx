import type { Filed, List, Task } from "../core";
import type { Layers } from "../layered";
import LayerHistory, { TaskLog } from "./LayerHistory";
import type { Layer } from "./LayerPages";
import LayerPr from "./LayerPr";
import LayerStep from "./LayerStep";

interface Props {
  task: Task;
  layers?: Layers;
  at: Layer;
  lists: List[];
  onGo: (layer: Layer) => void;
  onStepsSaid?: (keep: boolean, steps: string[]) => unknown;
  onUnmark?: (note: string) => void;
  onSaved?: (step: string) => void;
  onDoc?: (id: string) => void;
  onTask?: (id: string) => void;
  onError?: (problem: unknown) => void;
  /** Moves when a reference does, which the task itself does not say. */
  pointed?: number;
  papers?: readonly Filed[];
}

export default function LayerView({
  task,
  layers,
  at,
  lists,
  onGo,
  onStepsSaid,
  onUnmark,
  onSaved,
  onDoc,
  onTask,
  onError,
  pointed,
  papers,
}: Props) {
  switch (at.at) {
    case "step":
      return (
        <LayerStep
          task={task}
          layers={layers}
          step={at.step}
          onGo={onGo}
          onStepsSaid={task.status === "open" ? onStepsSaid : undefined}
          onUnmark={onUnmark}
          onSaved={onSaved}
          onDoc={onDoc}
          onTask={onTask}
          onError={onError}
          papers={papers}
        />
      );
    case "pr":
      return <LayerPr task={task} record={at.record} onGo={onGo} onError={onError} />;
    case "log":
      return (
        <TaskLog
          task={task}
          onGo={onGo}
          onError={onError}
          onDoc={onDoc}
          onTask={onTask}
          onUnmark={onUnmark}
        />
      );
    case "history":
      return (
        <LayerHistory
          task={task}
          lists={lists}
          step={at.step}
          pointed={pointed}
          onGo={onGo}
          onError={onError}
        />
      );
    default:
      return null;
  }
}
