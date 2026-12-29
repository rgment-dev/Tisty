import { useCallback, useState } from "react";
import { useAsked } from "./asked";
import { type References, type Task, taskReferences } from "./core";

/** What a task points at, read again with every fresh read of the task, when `moved` changes and when asked: `turn` counts those. */
export function useReferences(
  task: Task,
  moved: unknown,
  onError?: (problem: unknown) => void,
): { found: References | null; turn: number; again: () => void } {
  const [turn, setTurn] = useState(0);
  const again = useCallback(() => setTurn((one) => one + 1), []);
  const held = useAsked(
    async () => ({ of: task.id, found: await taskReferences(task.id) }),
    [task, turn, moved],
    onError,
    true,
  );
  return { found: held?.of === task.id ? held.found : null, turn, again };
}
