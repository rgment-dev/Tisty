// Rust may be busy with a round, and Tisty's own options never wait for it longer than this.
export const SEEN_WITHIN_MS = 300;

export const soon = <T>(answer: Promise<T>): Promise<T> =>
  Promise.race([
    answer,
    new Promise<never>((_ready, late) => {
      setTimeout(late, SEEN_WITHIN_MS);
    }),
  ]);
