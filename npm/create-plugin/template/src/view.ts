import type { TaskCard } from "tisty-api";
import { hello, onAsked, Refused, saidOf } from "../sdk/bridge.ts";
import { oneAtATime } from "../sdk/line.ts";
import { openTask, watchOpenTasks } from "./api/tasks.ts";
import { byDeadline } from "./core/by-deadline.ts";
import { type TaskList, taskList } from "./ui/task-list.ts";
import { wordsIn } from "./words/index.ts";

const refresh = oneAtATime(read);
let list: TaskList = { tasks: null, trouble: null };
let again: () => void = refresh;
let stop = () => {};

const words = () => wordsIn(document.documentElement.lang);
const drawList = taskList(document.body, { open, retry: () => again() });
const draw = () => drawList(list, words());

async function read() {
  again = refresh;
  stop();
  try {
    stop = await watchOpenTasks(hear);
  } catch (error) {
    tell(error, words().failed, refresh);
  }
}

function hear(tasks: readonly TaskCard[] | null) {
  if (tasks === null) return tell(null, words().failed, refresh);
  // Why a task was not opened stays until that one is mended.
  show({ tasks: byDeadline(tasks), trouble: again === refresh ? null : list.trouble });
}

async function open(id: string) {
  try {
    await openTask(id);
    if (list.trouble !== null) refresh();
  } catch (error) {
    // Tisty tells the person by itself what the plugin lacks, and offers it.
    if (error instanceof Refused && error.why === "denied") return;
    tell(error, words().notOpened, () => open(id));
  }
}

function tell(error: unknown, otherwise: string, retry: () => void) {
  again = retry;
  show({ ...list, trouble: saidOf(error) ?? otherwise });
}

function show(next: TaskList) {
  list = next;
  draw();
}

onAsked("look.changed", draw);
// Another day may have come while it was out of sight, with other tasks overdue.
document.addEventListener("visibilitychange", draw);
await hello;
draw();
refresh();
