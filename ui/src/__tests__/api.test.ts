import { describe, expect, it } from "vitest";
import { formatBytes, formatDownloads, progressPercent } from "../api";

describe("UI formatting helpers", () => {
  it("formats bytes cleanly", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(3 * 1024 * 1024)).toBe("3.0 MB");
  });

  it("formats download counts cleanly", () => {
    expect(formatDownloads(42)).toBe("42");
    expect(formatDownloads(1500)).toBe("1.5K");
    expect(formatDownloads(2_400_000)).toBe("2.4M");
  });

  it("calculates clamped progress percentage", () => {
    expect(progressPercent(0, 0)).toBe(0);
    expect(progressPercent(5, 10)).toBe(50);
    expect(progressPercent(15, 10)).toBe(100);
  });
});
