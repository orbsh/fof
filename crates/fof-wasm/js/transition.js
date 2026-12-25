// Timer wrapper for the FoF wasm transition binding.
//
// The core never reads a clock. This helper owns the requestAnimationFrame loop on the host side
// and forwards elapsed milliseconds to `transition_at`. It cancels a previous play on the same
// context, resolves `true` when the transition finishes, `false` on cancellation, and rejects on
// errors.

const defaultScheduler = {
  request: (callback) => requestAnimationFrame(callback),
  cancel: (handle) => cancelAnimationFrame(handle),
  timeout: (callback, ms) => setTimeout(callback, ms),
  clearTimeout: (handle) => clearTimeout(handle),
};

const active = new Map();

/**
 * Play a transition from the context's committed document to `payload`.
 *
 * `payload` selects the binding: `{ spec, data?, state?, duration_ms, easing? }` is a
 * row-driven transition, `{ delta, duration_ms, easing?, baselines? }` is a data-delta
 * transition, and `{ morph: true, spec, data?, state?, duration_ms, easing? }` is a cross-spec
 * scene morph (`morph_transition_start`; the helper strips the marker before calling wasm).
 *
 * `options.timeout_ms` (optional, finite and non-negative) forces the transition to its target
 * frame after that wall-clock time even if the frame scheduler stalls; the promise still resolves
 * `true`. The returned controller also exposes `finish()` for an immediate force-finish.
 *
 * @param {object} wasm  the initialized fof_wasm module namespace
 * @param {number} ctx   context id returned by mount
 * @param {object} payload  see above
 * @param {{request: (cb: (now: number) => void) => number, cancel: (handle: number) => void, timeout?: (cb: () => void, ms: number) => number, clearTimeout?: (handle: number) => void}} [scheduler]
 * @param {{timeout_ms?: number}} [options]
 * @returns {{promise: Promise<boolean>, cancel: () => void, finish: () => void}}
 */
export function playTransition(wasm, ctx, payload, scheduler = defaultScheduler, options = {}) {
  const timeoutMs = options && typeof options === "object" ? options.timeout_ms : undefined;
  if (
    timeoutMs !== undefined &&
    (typeof timeoutMs !== "number" || !Number.isFinite(timeoutMs) || timeoutMs < 0)
  ) {
    throw new RangeError("playTransition: timeout_ms must be a finite non-negative number");
  }

  const previous = active.get(ctx);
  if (previous) previous.cancel();

  const isDelta = payload && typeof payload === "object" && "delta" in payload;
  const isMorph = !isDelta && payload && typeof payload === "object" && payload.morph === true;
  let startPayload = payload;
  if (isMorph) {
    startPayload = { ...payload };
    delete startPayload.morph;
  }
  const startTransition = isDelta
    ? wasm.transition_delta
    : isMorph
      ? wasm.morph_transition_start
      : wasm.transition_start;
  startTransition(ctx, startPayload);

  const hasSchedulerTimeout =
    scheduler &&
    typeof scheduler.timeout === "function" &&
    typeof scheduler.clearTimeout === "function";

  let handle = null;
  let timeoutHandle = null;
  let started = false;
  let start = 0;
  let done = false;
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });

  const clearTimeoutHandle = () => {
    if (timeoutHandle === null) return;
    if (hasSchedulerTimeout) scheduler.clearTimeout(timeoutHandle);
    else clearTimeout(timeoutHandle);
    timeoutHandle = null;
  };

  const cancelPending = () => {
    if (handle === null) return;
    scheduler.cancel(handle);
    handle = null;
  };

  const finish = (value) => {
    if (done) return;
    done = true;
    clearTimeoutHandle();
    cancelPending();
    active.delete(ctx);
    resolve(value);
  };

  const fail = (error) => {
    if (done) return;
    done = true;
    clearTimeoutHandle();
    cancelPending();
    active.delete(ctx);
    reject(error);
  };

  const finishNow = () => {
    if (done) return;
    let finished;
    try {
      finished = wasm.transition_at(ctx, payload && payload.duration_ms);
    } catch (error) {
      fail(error);
      return;
    }
    if (finished) finish(true);
    else fail(new Error("playTransition: finish did not complete the transition"));
  };

  const controller = {
    promise,
    cancel() {
      if (done) return;
      done = true;
      clearTimeoutHandle();
      cancelPending();
      active.delete(ctx);
      try {
        wasm.transition_cancel(ctx);
      } catch (error) {
        reject(error);
        return;
      }
      resolve(false);
    },
    finish() {
      finishNow();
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
      fail(error);
      return;
    }
    if (finished) {
      finish(true);
      return;
    }
    handle = scheduler.request(step);
  };

  active.set(ctx, controller);
  if (timeoutMs !== undefined) {
    const onTimeout = () => {
      timeoutHandle = null;
      finishNow();
    };
    timeoutHandle = hasSchedulerTimeout
      ? scheduler.timeout(onTimeout, timeoutMs)
      : setTimeout(onTimeout, timeoutMs);
  }
  handle = scheduler.request(step);
  return controller;
}
