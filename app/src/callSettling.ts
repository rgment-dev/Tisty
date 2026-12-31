import { type CallShown, callShown, callTake, reviewLeave } from "./api/reviews";
import { LeftOut } from "./plugins/asking/asking";
import { reviewsChanged } from "./reviewSettling";

export type { CallShown } from "./api/reviews";

const CALL = "a-";

export const isCall = (review: string) => review.startsWith(CALL);

/** None once it is taken out for having nothing left to do. */
export const callWaiting = async (review: string): Promise<CallShown | null> => {
  const call = await callShown(review);
  if (!call) reviewsChanged();
  return call;
};

export const leaveCall = (call: CallShown): Promise<void> =>
  reviewLeave(call.review, call.print).finally(reviewsChanged);

/** Does what the person read. `done` hears it even when some file could not be written. */
export async function takeCall(
  { review, question }: CallShown,
  done: () => Promise<void> | void = () => undefined,
): Promise<void> {
  if (!question) return;
  const written = await callTake(review, question.ticket).finally(reviewsChanged);
  await done();
  if (written.left.length > 0) throw new LeftOut(written.left);
}
