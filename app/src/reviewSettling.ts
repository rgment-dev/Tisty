import {
  type ReviewLeaves,
  type ReviewPick,
  type ReviewShown,
  reviewLeave,
  reviewTake,
} from "./api/reviews";

export {
  type ReviewLeaves,
  type ReviewPick,
  type ReviewShown,
  type ReviewTold,
  reviewShown,
  reviewsTold,
} from "./api/reviews";

/** Told to this window each time something begins to wait, or is decided. */
export const REVIEWS_CHANGED = "tisty:reviews";

export const reviewsChanged = () => void window.dispatchEvent(new Event(REVIEWS_CHANGED));

/** What the person decided of it. */
export type ReviewSaid =
  { readonly take: ReviewLeaves; readonly picks: readonly ReviewPick[] } | "leave";

export const settleReview = (shown: ReviewShown, said: ReviewSaid): Promise<void> =>
  (said === "leave"
    ? reviewLeave(shown.review, shown.print)
    : reviewTake(shown.review, said.picks, said.take)
  ).finally(reviewsChanged);
