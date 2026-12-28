import type { Volume } from "../core";
import { Diamond } from "./RowIcons";
import { stepsWaiting } from "./stepsWaiting";

/// Ticked of all, and apart the steps an agent said done that still wait on the person.
export default function StepCount({ volume }: { volume: Volume }) {
  if (!volume.steps) return null;
  return (
    <>
      {`${volume.steps_done ?? 0}/${volume.steps}`}
      <StepsSaid volume={volume} />
    </>
  );
}

export function StepsSaid({ volume }: { volume: Volume }) {
  const said = volume.steps_said ?? 0;
  if (!volume.steps || said === 0) return null;
  return (
    <span
      title={stepsWaiting(String(said))}
      className="relative ml-1 inline-block whitespace-nowrap text-hue-teal"
    >
      <span aria-hidden="true">
        <Diamond full className="mr-0.5 inline-block size-2.5 align-[-1px]" />
        {said}
      </span>
      <span className="sr-only"> · {stepsWaiting(String(said))}</span>
    </span>
  );
}
