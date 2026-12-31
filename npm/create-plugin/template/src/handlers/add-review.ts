import { countOpenTasks, createTask } from "../api/tasks.ts";
import type { Words } from "../words/index.ts";

export async function addReview(words: Words): Promise<void> {
  await createTask(words.review(await countOpenTasks()));
}
