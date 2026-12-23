import { describe, expect, it, vi } from "vitest";
import {
  LogRingBuffer,
  createRafBatcher,
  createThrottledUpdater,
} from "../utils/perf";

describe("LogRingBuffer", () => {
  it("stores lines in order up to capacity", () => {
    const buf = new LogRingBuffer(4);
    buf.push("a");
    buf.push("b");
    buf.push("c");
    expect(buf.length).toBe(3);
    expect(buf.toArray()).toEqual(["a", "b", "c"]);
  });

  it("evicts oldest lines when exceeding capacity", () => {
    const buf = new LogRingBuffer(3);
    buf.pushMany(["1", "2", "3", "4", "5"]);
    expect(buf.length).toBe(3);
    expect(buf.toArray()).toEqual(["3", "4", "5"]);
  });

  it("clears cleanly and accepts new lines", () => {
    const buf = new LogRingBuffer(2);
    buf.pushMany(["x", "y", "z"]);
    buf.clear();
    expect(buf.length).toBe(0);
    expect(buf.toArray()).toEqual([]);
    buf.push("fresh");
    expect(buf.toArray()).toEqual(["fresh"]);
  });
});

describe("createRafBatcher", () => {
  it("batches multiple pushes into a single frame flush", () => {
    const flushed: string[][] = [];
    let scheduledCb: (() => void) | null = null;
    const batcher = createRafBatcher<string>(
      (items) => flushed.push(items),
      (cb) => {
        scheduledCb = cb;
        return 1;
      },
      () => {
        scheduledCb = null;
      }
    );

    batcher.push("line 1");
    batcher.push("line 2");
    batcher.push("line 3");
    expect(flushed).toEqual([]);
    expect(scheduledCb).not.toBeNull();

    scheduledCb!();
    expect(flushed).toEqual([["line 1", "line 2", "line 3"]]);
  });

  it("drops pending items on dispose", () => {
    const flushed: string[][] = [];
    let cancelled = false;
    const batcher = createRafBatcher<string>(
      (items) => flushed.push(items),
      () => 42,
      () => {
        cancelled = true;
      }
    );

    batcher.push("ignored");
    batcher.dispose();
    expect(cancelled).toBe(true);
    batcher.flushNow();
    expect(flushed).toEqual([]);
  });
});

describe("createThrottledUpdater", () => {
  it("throttles bursts and emits the latest value", () => {
    vi.useFakeTimers();
    let clock = 1000;
    const received: number[] = [];
    const updater = createThrottledUpdater<number>(
      (v) => received.push(v),
      100,
      () => clock
    );

    updater.push(1);
    expect(received).toEqual([1]);

    clock += 20;
    updater.push(2);
    clock += 20;
    updater.push(3);
    expect(received).toEqual([1]);

    clock += 80;
    vi.advanceTimersByTime(100);
    expect(received).toEqual([1, 3]);

    // Immediate flush bypasses interval (e.g. 100% completion)
    updater.push(100, true);
    expect(received).toEqual([1, 3, 100]);

    updater.dispose();
    vi.useRealTimers();
  });
});
