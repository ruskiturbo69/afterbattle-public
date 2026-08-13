import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { TrendChart } from "./TrendChart";
import type { PerformanceMetricTrend, PerformanceTrendPoint } from "./types";

const point = (ordinal: number, value: number | null, sampleSize = value === null ? 0 : 5): PerformanceTrendPoint => ({ ordinal, battleTime: Date.UTC(2026, 6, ordinal), value, sampleSize, coverage: value === null ? 0 : 1, vehicleId: null });
const trend = (points: PerformanceTrendPoint[]): PerformanceMetricTrend => ({ metric: "damage", currentValue: 1_500, previousValue: 1_300, absoluteDelta: 200, relativeDelta: 15.4, percentagePointDelta: null, direction: "up", currentSampleSize: 10, previousSampleSize: 10, currentCoverage: 1, previousCoverage: 1, meaningful: true, points });

describe("TrendChart", () => {
  afterEach(cleanup);
  it("renders loading, empty and controlled error states", () => {
    const view = render(<TrendChart trend={null} language="en" loading/>);
    expect(screen.getByText("Loading trends…")).toBeInTheDocument();
    view.rerender(<TrendChart trend={null} language="en"/>);
    expect(screen.getByText("Not enough data for this chart.")).toBeInTheDocument();
    view.rerender(<TrendChart trend={null} language="en" error/>);
    expect(screen.getByText("Trends are temporarily unavailable.")).toBeInTheDocument();
  });

  it("preserves missing-value gaps, exposes a description and supports keyboard points", () => {
    const view = render(<TrendChart trend={trend([point(1, 1_000), point(2, 1_200), point(3, null), point(4, 1_500), point(5, 1_700)])} language="en"/>);
    expect(screen.getByRole("img", { name: "Performance trend chart: Damage" })).toBeInTheDocument();
    expect(view.container.querySelectorAll(".chart-line")).toHaveLength(2);
    expect(view.container.querySelectorAll(".chart-point")).toHaveLength(4);
    expect(view.container.querySelectorAll(".chart-point")[0]).toHaveAttribute("tabindex", "0");
    fireEvent.focus(view.container.querySelectorAll(".chart-point")[0]);
    expect(view.container.querySelector(".chart-tooltip")).toHaveTextContent("1 Jul · 1,000");
    expect(view.container.querySelector(".chart-tooltip")).toHaveTextContent("n=5");
    fireEvent.keyDown(view.container.querySelectorAll(".chart-point")[3], { key: "Enter" });
    expect(view.container.querySelector(".chart-tooltip")).toHaveTextContent("5 Jul · 1,700");
    expect(view.container.querySelectorAll(".chart-axis-x")[0]).toHaveTextContent("1 Jul");
    expect(view.container.textContent).not.toContain("#1");
    expect(view.container.textContent).not.toContain("technical_");
  });

  it("explains a missing previous window instead of showing a generic unavailable delta", () => {
    const partial = { ...trend([point(1, 1_000)]), direction: "unavailable" as const, relativeDelta: null, previousSampleSize: 3, previousCoverage: 0.3 };
    render(<TrendChart trend={partial} language="en"/>);
    expect(screen.getByText("No complete previous window")).toBeInTheDocument();
    expect(screen.queryByText("Data unavailable")).not.toBeInTheDocument();
  });
});
