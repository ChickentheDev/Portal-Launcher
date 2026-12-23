import { useEffect, useState } from "react";

export const DEFAULT_LOG_CAPACITY = 5000;

/**
 * Fixed-capacity circular buffer for game log lines.
 * O(1) push with no array shifting; drops oldest lines when full.
 */
export class LogRingBuffer {
  private buf: string[];
  private head = 0;
  private count = 0;
  readonly capacity: number;

  constructor(capacity = DEFAULT_LOG_CAPACITY) {
    this.capacity = Math.max(1, Math.floor(capacity));
    this.buf = new Array<string>(this.capacity);
  }

  get length(): number {
    return this.count;
  }

  push(line: string): void {
    const idx = (this.head + this.count) % this.capacity;
    this.buf[idx] = line;
    if (this.count < this.capacity) {
      this.count++;
    } else {
      this.head = (this.head + 1) % this.capacity;
    }
  }

  pushMany(lines: readonly string[]): void {
    for (let i = 0; i < lines.length; i++) {
      this.push(lines[i]);
    }
  }

  clear(): void {
    this.buf = new Array<string>(this.capacity);
    this.head = 0;
    this.count = 0;
  }

  toArray(): string[] {
    if (this.count === 0) return [];
    const out = new Array<string>(this.count);
    for (let i = 0; i < this.count; i++) {
      out[i] = this.buf[(this.head + i) % this.capacity];
    }
    return out;
  }
}

type FrameScheduler = (cb: () => void) => number;
type FrameCanceller = (id: number) => void;

function defaultScheduleFrame(cb: () => void): number {
  if (typeof requestAnimationFrame === "function") {
    return requestAnimationFrame(cb);
  }
  return setTimeout(cb, 16) as unknown as number;
}

function defaultCancelFrame(id: number): void {
  if (typeof cancelAnimationFrame === "function") {
    cancelAnimationFrame(id);
  } else {
    clearTimeout(id);
  }
}

/**
 * Batches high-frequency items (such as JVM log lines) and flushes them
 * at most once per animation frame.
 */
export function createRafBatcher<T>(
  onFlush: (batch: T[]) => void,
  schedule: FrameScheduler = defaultScheduleFrame,
  cancel: FrameCanceller = defaultCancelFrame
) {
  let queue: T[] = [];
  let frameId: number | null = null;

  const flush = () => {
    frameId = null;
    if (queue.length === 0) return;
    const batch = queue;
    queue = [];
    onFlush(batch);
  };

  return {
    push(item: T) {
      queue.push(item);
      if (frameId === null) {
        frameId = schedule(flush);
      }
    },
    flushNow() {
      if (frameId !== null) {
        cancel(frameId);
        frameId = null;
      }
      flush();
    },
    dispose() {
      if (frameId !== null) {
        cancel(frameId);
        frameId = null;
      }
      queue = [];
    },
  };
}

/**
 * Throttles rapid progress updates to ~10/s (default 100ms) while preserving
 * the latest payload and aligning flushes with animation frames.
 */
export function createThrottledUpdater<T>(
  onUpdate: (value: T) => void,
  intervalMs = 100,
  now: () => number = () => Date.now()
) {
  let lastEmit = 0;
  let pending: T | undefined;
  let hasPending = false;
  let timerId: ReturnType<typeof setTimeout> | null = null;
  let frameId: number | null = null;

  const emit = (val: T) => {
    lastEmit = now();
    onUpdate(val);
  };

  const flushPending = () => {
    timerId = null;
    frameId = null;
    if (!hasPending) return;
    const val = pending as T;
    pending = undefined;
    hasPending = false;
    emit(val);
  };

  return {
    push(value: T, immediate = false) {
      const elapsed = now() - lastEmit;
      if (immediate || (elapsed >= intervalMs && timerId === null && frameId === null)) {
        if (timerId !== null) {
          clearTimeout(timerId);
          timerId = null;
        }
        if (frameId !== null) {
          defaultCancelFrame(frameId);
          frameId = null;
        }
        hasPending = false;
        pending = undefined;
        emit(value);
        return;
      }

      pending = value;
      hasPending = true;
      if (timerId === null && frameId === null) {
        const wait = Math.max(0, intervalMs - elapsed);
        timerId = setTimeout(() => {
          timerId = null;
          frameId = defaultScheduleFrame(flushPending);
        }, wait);
      }
    },
    dispose() {
      if (timerId !== null) {
        clearTimeout(timerId);
        timerId = null;
      }
      if (frameId !== null) {
        defaultCancelFrame(frameId);
        frameId = null;
      }
      hasPending = false;
      pending = undefined;
    },
  };
}

/**
 * Debounces a changing value by `delayMs` (default 300ms).
 */
export function useDebouncedValue<T>(value: T, delayMs = 300): T {
  const [debounced, setDebounced] = useState(value);

  useEffect(() => {
    const id = setTimeout(() => setDebounced(value), delayMs);
    return () => clearTimeout(id);
  }, [value, delayMs]);

  return debounced;
}
