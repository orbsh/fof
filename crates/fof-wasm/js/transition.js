// Timer wrapper for the FoF wasm transition binding.
//
// The core never reads a clock. This helper owns the requestAnimationFrame loop on the host side
// and forwards elapsed milliseconds to `transition_at`. It cancels a previous play on the same
// context, resolves `true` when the transition finishes, `false` on cancellation, and rejects on
// errors.

const defaultScheduler = {
  request: (callback) => requestAnimationFrame(callback),
  cancel: (handle) => cancelAnimationFrame(handle),
};

const active = new Map();

/**
 * Play a transition from the context's committed document to `payload`.
 *
 * @param {object} wasm  the initialized fof_wasm module namespace
 * @param {number} ctx   context id returned by mount
 * @param {object} payload  { spec, data?, state?, duration_ms, easing? }
 * @param {{request: (cb: (now: number) => void) => number, cancel: (handle: number) => void}} [scheduler]
 * @returns {{promise: Promise<boolean>, cancel: () => void}}
 */
export function playTransition(wasm, ctx, payload, scheduler = defaultScheduler) {
  const previous = active.get(ctx);
  if (previous) previous.cancel();

  const startTransition = payload && typeof payload === "object" && "delta" in payload
    ? wasm.transition_delta
    : wasm.transition_start;
  startTransition(ctx, payload);

  let handle = null;
  let started = false;
  let start = 0;
  let done = false;
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });

  const finish = (value) => {
    done = true;
    active.delete(ctx);
    resolve(value);
  };

  const controller = {
    promise,
    cancel() {
      if (done) return;
      done = true;
      if (handle !== null) scheduler.cancel(handle);
      active.delete(ctx);
      try {
        wasm.transition_cancel(ctx);
      } catch (error) {
        reject(error);
        return;
      }
      resolve(false);
    },
  };

  const step = (now) => {
    if (done) return;
    if (!started) {
      started = true;
      start = now;
    }
    let finished;
    try {
      finished = wasm.transition_at(ctx, now - start);
    } catch (error) {
      done = true;
      active.delete(ctx);
      reject(error);
      return;
    }
    if (finished) {
      finish(true);
      return;
    }
    handle = scheduler.request(step);
  };

  active.set(ctx, controller);
  handle = scheduler.request(step);
  return controller;
}
