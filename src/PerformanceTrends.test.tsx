import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { PerformanceTrendsPanel } from "./PerformanceTrends";
import type { PerformanceTrendRange, PerformanceTrendReport } from "./types";

const mocks = vi.hoisted(() => ({ performanceTrends: vi.fn() }));
vi.mock("./api", () => ({ api: mocks }));

const report = (range: PerformanceTrendRange, vehicleId: number | null): PerformanceTrendReport => ({
  version: "performance-trend-v1", range, scope: vehicleId === null ? { kind: "global" } : { kind: "vehicle", vehicleId }, currentBattleCount: 30, previousBattleCount: 30, highlight: null, lowlight: null, generatedAt: 1,
  metrics: ["wn8", "damage", "survival", "win_rate"].map(metric => ({ metric, currentValue: 1_500, previousValue: 1_400, absoluteDelta: 100, relativeDelta: metric === "wn8" || metric === "damage" ? 7.1 : null, percentagePointDelta: metric === "survival" || metric === "win_rate" ? 5 : null, direction: "neutral", currentSampleSize: 30, previousSampleSize: 30, currentCoverage: 1, previousCoverage: 1, meaningful: false, points: [{ ordinal: 1, battleTime: 1, value: 1_500, sampleSize: 5, coverage: 1, vehicleId }] })) as PerformanceTrendReport["metrics"],
});

describe("PerformanceTrendsPanel", () => {
  beforeEach(() => { mocks.performanceTrends.mockImplementation(async (range: PerformanceTrendRange, vehicleId: number | null) => report(range, vehicleId)); });
  afterEach(() => { cleanup(); vi.clearAllMocks(); });

  it("starts with WN8 and Last30, then switches metrics and all ranges", async () => {
    render(<PerformanceTrendsPanel language="en"/>);
    await waitFor(() => expect(mocks.performanceTrends).toHaveBeenCalledWith("last30", null));
    expect(screen.getByRole("button", { name: "WN8" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Last 30 battles" })).toHaveAttribute("aria-pressed", "true");
    for (const metric of ["Damage", "Survival", "Win rate"]) {
      fireEvent.click(screen.getByRole("button", { name: metric }));
      expect(screen.getByRole("button", { name: metric })).toHaveAttribute("aria-pressed", "true");
    }
    for (const [label, range] of [["Last 10 battles", "last10"], ["Last 100 battles", "last100"], ["Last 30 battles", "last30"]] as const) {
      fireEvent.click(screen.getByRole("button", { name: label }));
      await waitFor(() => expect(mocks.performanceTrends).toHaveBeenCalledWith(range, null));
    }
  });

  it("passes the exact vehicle id to the shared vehicle-report chart", async () => {
    render(<PerformanceTrendsPanel language="en" vehicleId={33345}/>);
    await waitFor(() => expect(mocks.performanceTrends).toHaveBeenCalledWith("last30", 33345));
  });

  it("does not let a stale range response overwrite the newer selection", async () => {
    let resolveFirst!: (value: PerformanceTrendReport) => void;
    const first = new Promise<PerformanceTrendReport>(resolve => { resolveFirst = resolve; });
    mocks.performanceTrends.mockImplementationOnce(() => first).mockImplementation(async (range: PerformanceTrendRange, vehicleId: number | null) => report(range, vehicleId));
    render(<PerformanceTrendsPanel language="en"/>);
    await waitFor(() => expect(mocks.performanceTrends).toHaveBeenCalledWith("last30", null));
    fireEvent.click(screen.getByRole("button", { name: "Last 10 battles" }));
    await waitFor(() => expect(mocks.performanceTrends).toHaveBeenCalledWith("last10", null));
    resolveFirst(report("last30", null));
    await waitFor(() => expect(screen.getByRole("button", { name: "Last 10 battles" })).toHaveAttribute("aria-pressed", "true"));
    expect(screen.getByRole("button", { name: "Last 30 battles" })).toHaveAttribute("aria-pressed", "false");
  });
});
