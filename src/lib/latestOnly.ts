// The latest call wins on screen: a settings save answers with every setting as saved then, so
// with two quick saves the first answer (without the second change) would flash over the second
// change before the second answer lands. Pure, tested in latestOnly.test.mjs.

/**
 * `run`, where only the answer of the latest call is handed back: a call superseded by a newer
 * one resolves `null` (its answer, or its error, is dropped: the newer call's answer is the one
 * to show, and it was read after this one was written). The latest call's error is thrown.
 */
export function latestOnly<A extends unknown[], R>(run: (...args: A) => Promise<R>): (...args: A) => Promise<R | null> {
  let issued = 0;
  return async (...args: A) => {
    const mine = ++issued;
    try {
      const value = await run(...args);
      return mine === issued ? value : null;
    } catch (e) {
      if (mine === issued) throw e;
      console.warn("an older save failed; a newer one is in flight", e);
      return null;
    }
  };
}
