/// However many ask at once, one question is out and at most one waits behind it: that one is asked after every
/// change that came before it, so it answers them all.
export const oneBehind = <T>(ask: () => Promise<T>): (() => Promise<T>) => {
  let out: Promise<unknown> | null = null;
  let behind: Promise<T> | null = null;
  const go = (): Promise<T> => {
    const asked = ask();
    const over = () => {
      if (out === done) out = null;
    };
    const done: Promise<unknown> = asked.then(over, over);
    out = done;
    return asked;
  };
  return () => {
    if (behind) return behind;
    if (!out) return go();
    behind = out.then(() => {
      behind = null;
      return go();
    });
    return behind;
  };
};
