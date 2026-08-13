import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { BaselinePanel, SessionBaselinePanel } from "./BaselineUi";
import type { BaselineDelta, BaselineScope, BaselineWindowKind, BaselineWindowResult, PlayerBaselinePresentation, SessionBaselineComparison, SessionWn8Presentation, VehicleBaselinePresentation, VehicleSessionBaselineComparison } from "./types";

const exclusions = { partialOrIncomplete: 1, unsupportedFeatureSchema: 0, vehicleIdConflict: 0, missingVehicleId: 0, vehicleNotInExpectedValues: 0, missingDamage: 0, missingFrags: 0, missingSpots: 0, missingDefense: 0, missingResult: 0, invalidNumericInput: 0 };
const wn8 = (value: number | null, eligible: number, total: number): SessionWn8Presentation => ({ state: value === null ? "unavailable" : "available", value, eligibleBattles: eligible, totalBattles: total, coverageRatio: total === 0 ? 0 : eligible / total, exclusions, formulaVersion: "wn8-standard-v1", snapshotSourceVersion: value === null ? null : "2026-07-10", snapshotSha256: value === null ? null : "safe-sha", unavailableReason: value === null ? "expected_values_unavailable" : null });
const metric = (value: number | null, eligible: number, candidates: number) => ({ value, eligibleBattles: eligible, candidateBattles: candidates });
const windowResult = (window: BaselineWindowKind, eligible: number, candidates: number, value: number, scope: BaselineScope = "player"): BaselineWindowResult => ({
  baselineVersion: "personal-baseline-v1", scope, window, cutoff: 2_000, vehicleId: scope === "vehicle" ? 1 : null,
  candidateBattles: candidates, eligibleBattles: eligible, coverageRatio: candidates === 0 ? 0 : eligible / candidates,
  confidence: eligible < 10 ? "insufficient" : eligible < 30 ? "preliminary" : eligible < 50 ? "useful" : eligible < 100 ? "reliable" : "stable",
  firstBattleAt: candidates ? 1_000 : null, lastBattleAt: candidates ? 1_900 : null, wn8: wn8(candidates ? value : null, eligible, candidates),
  winRate: metric(candidates ? 55 : null, eligible, candidates), survivalRate: metric(candidates ? 40 : null, eligible, candidates),
  averageDamage: metric(candidates ? 2_500 : null, eligible, candidates), averageAssist: metric(candidates ? 350 : null, eligible, candidates),
  averageFrags: metric(candidates ? 1.2 : null, eligible, candidates), averageXp: metric(candidates ? 1_000 : null, eligible, candidates),
  normalized: { damage: candidates ? 1.2 : null, frags: candidates ? 1.1 : null, spots: candidates ? 0.9 : null, defense: candidates ? 12.67 : null, win: candidates ? 1.02 : null },
  formulaVersion: "wn8-standard-v1", snapshotSourceVersion: value === null ? null : "2026-07-10", snapshotSha256: value === null ? null : "safe-sha",
});
const playerPresentation = (last10 = 10, last30 = 18, last100 = 55, candidates = 519): PlayerBaselinePresentation => ({ baselineVersion: "personal-baseline-v1", cutoff: 2_000, windows: [windowResult("last10", last10, candidates, 1_010), windowResult("last30", last30, candidates, 3_030), windowResult("last100", last100, candidates, 5_050)] });
const vehiclePresentation = (eligible: number): VehicleBaselinePresentation => ({ baselineVersion: "personal-baseline-v1", cutoff: 2_000, vehicleId: 1, vehicleKey: "vehicle-1", tankName: "Tank One", windows: [windowResult("last10", Math.min(eligible, 10), eligible, 1_010, "vehicle"), windowResult("last30", Math.min(eligible, 30), eligible, 3_030, "vehicle"), windowResult("last100", eligible, eligible, 5_050, "vehicle")] });
const delta = (current: number | null, baseline: number | null): BaselineDelta => {
  if (current === null || baseline === null) return { currentValue: current, baselineValue: baseline, absoluteDelta: null, relativeDeltaPercent: null, comparisonState: "unavailable" };
  const absoluteDelta = current - baseline;
  return { currentValue: current, baselineValue: baseline, absoluteDelta, relativeDeltaPercent: baseline === 0 ? null : absoluteDelta / baseline * 100, comparisonState: absoluteDelta > 0 ? "above" : absoluteDelta < 0 ? "below" : "equal" };
};
const vehicle = (vehicleId: number, tankName: string, eligible = 18): VehicleSessionBaselineComparison => ({
  vehicleId, vehicleKey: `vehicle-${vehicleId}`, tankName, sessionBattles: 2, sessionEligibleBattles: 2,
  baseline: { ...windowResult("last100", eligible, 20, 2_000, "vehicle"), vehicleId },
  wn8: delta(2_200, 2_000), damage: delta(3_300, 3_000), winRate: delta(60, 50), survivalRate: delta(40, 50), assist: delta(300, 400),
});
const sessionComparison = (kind: SessionBaselineComparison["kind"], eligible = 18): SessionBaselineComparison => ({
  baselineVersion: "personal-baseline-v1", sessionId: "session", cutoff: 2_000, kind, sessionBattles: kind === "multi_vehicle" ? 4 : 2,
  globalBaseline: windowResult("last100", 55, 60, 2_049), globalWn8: delta(2_200, 2_000),
  globalNormalized: { damage: delta(1.2, 1), frags: delta(0.9, 1), spots: delta(1, 1), defense: delta(12.67, 1), win: delta(1.1, 1) },
  vehicles: kind === "no_comparable_battles" ? [] : kind === "multi_vehicle" ? [vehicle(1, "Tank One", eligible), vehicle(2, "Tank Two", eligible)] : [vehicle(1, "Tank One", eligible)],
  insights: { version: "session-deviation-v1", state: "unavailable", summaries: [], unavailableReason: "no_comparable_battles" },
});

afterEach(cleanup);

describe("personal baseline information hierarchy", () => {
  it("shows the global primary metrics while both detail levels stay closed", () => {
    const view = render(<BaselinePanel presentation={playerPresentation(10, 18, 55)} language="en"/>);
    expect(screen.getByText("Preliminary norm")).toBeInTheDocument();
    expect(screen.getByLabelText("WN8 1,010, Above average")).toBeInTheDocument();
    expect(screen.getByText("Avg damage")).toBeInTheDocument();
    expect(screen.getByText("Win rate")).toBeInTheDocument();
    expect(screen.getByText("Survival")).toBeInTheDocument();
    expect(screen.getByText("Latest 10 qualifying battles")).toBeInTheDocument();
    expect(screen.queryByText("Avg assist")).not.toBeInTheDocument();
    expect(screen.queryByText("Normalized defense")).not.toBeInTheDocument();
    expect(view.container.querySelectorAll("button[aria-expanded='false']")).toHaveLength(2);
  });

  it("separates additional statistics from methodology and metadata", () => {
    render(<BaselinePanel presentation={playerPresentation(10, 18, 55)} language="en"/>);
    fireEvent.click(screen.getByRole("button", { name: "More statistics" }));
    expect(screen.getByText("Avg assist")).toBeInTheDocument();
    expect(screen.getByText("Avg frags")).toBeInTheDocument();
    expect(screen.getByText("Avg XP")).toBeInTheDocument();
    expect(screen.getByText("WN8 coverage 10/10")).toBeInTheDocument();
    expect(screen.queryByText("Snapshot SHA-256")).not.toBeInTheDocument();
    expect(screen.queryByText("Normalized defense")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Methodology and data quality" }));
    expect(screen.getByText("Normalized defense")).toBeInTheDocument();
    expect(screen.getByText("Snapshot SHA-256")).toBeInTheDocument();
    expect(screen.getByText("safe-sha")).toBeInTheDocument();
    expect(screen.getByText("Partial or incomplete")).toBeInTheDocument();
  });

  it("selects the automatic window and updates primary metrics and source after a manual change", () => {
    render(<BaselinePanel presentation={playerPresentation(10, 30, 55)} language="en"/>);
    expect(screen.getByLabelText("WN8 3,030, Super unicum")).toBeInTheDocument();
    expect(screen.getByText("Latest 30 qualifying battles")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "More statistics" }));
    expect(screen.getByRole("tab", { name: "Last 30 battles" })).toHaveAttribute("aria-selected", "true");
    fireEvent.click(screen.getByRole("tab", { name: "Last 10 battles" }));
    expect(screen.getByLabelText("WN8 1,010, Above average")).toBeInTheDocument();
    expect(screen.getByText("Latest 10 qualifying battles")).toBeInTheDocument();
  });

  it("shows real results and progress instead of calling two battles a norm", () => {
    render(<BaselinePanel presentation={vehiclePresentation(2)} language="en"/>);
    expect(screen.getByText("Results so far on this vehicle")).toBeInTheDocument();
    expect(screen.getByText("Insufficient data · 2 battles")).toBeInTheDocument();
    expect(screen.getByText("So far · 2 qualifying battles")).toBeInTheDocument();
    expect(screen.getByLabelText("WN8 1,010, Above average")).toBeInTheDocument();
    expect(screen.getByText("Avg damage")).toBeInTheDocument();
    expect(screen.getByText("Survival")).toBeInTheDocument();
    expect(screen.getByText("Win rate")).toBeInTheDocument();
    expect(screen.getByText("2/10 battles toward a preliminary norm")).toBeInTheDocument();
    expect(screen.getByText("Play 8 more battles with this vehicle to create a preliminary norm.")).toBeInTheDocument();
    expect(document.querySelector(".norm-delta")).toBeNull();
  });

  it("labels preliminary and useful vehicle samples with four primary metrics", () => {
    const view = render(<BaselinePanel presentation={vehiclePresentation(18)} language="en"/>);
    expect(screen.getByText("Preliminary norm on this vehicle")).toBeInTheDocument();
    expect(screen.getByText("This sample may still change noticeably.")).toBeInTheDocument();
    expect(view.container.querySelectorAll(".wn8-pill, .norm-main-metric")).toHaveLength(4);
    view.rerender(<BaselinePanel presentation={vehiclePresentation(30)} language="en"/>);
    expect(screen.getByText("Your norm on this vehicle")).toBeInTheDocument();
    expect(screen.getByText("Useful sample · 30 battles")).toBeInTheDocument();
    expect(view.container.querySelectorAll(".wn8-pill, .norm-main-metric")).toHaveLength(4);
  });

  it("shows current, norm and change columns and keeps extra metrics in level two", () => {
    const view = render(<SessionBaselinePanel comparison={sessionComparison("single_vehicle")} language="en"/>);
    const table = screen.getByRole("table", { name: "Session comparison" });
    expect(within(table).getByRole("columnheader", { name: "Metric" })).toBeInTheDocument();
    expect(within(table).getByRole("columnheader", { name: "This session" })).toBeInTheDocument();
    expect(within(table).getByRole("columnheader", { name: "Your norm" })).toBeInTheDocument();
    expect(within(table).getByRole("columnheader", { name: "Change" })).toBeInTheDocument();
    expect(within(table).getByText("2,200")).toBeInTheDocument();
    expect(within(table).getByText("2,000")).toBeInTheDocument();
    expect(view.container.querySelectorAll(".session-norm-row")).toHaveLength(3);
    expect(screen.queryByText("Avg assist")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "More statistics" }));
    expect(screen.getByText("Avg assist")).toBeInTheDocument();
    expect(view.container.querySelectorAll(".session-norm-row")).toHaveLength(5);
    expect(screen.queryByText("Snapshot SHA-256")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Methodology and data quality" }));
    expect(screen.getByText("Snapshot SHA-256")).toBeInTheDocument();
  });

  it("shows current single-vehicle results but no evaluated delta for insufficient history", () => {
    const view = render(<SessionBaselinePanel comparison={sessionComparison("single_vehicle", 1)} language="pl"/>);
    expect(screen.getByText("Za mało wcześniejszych bitew do porównania · 1/10.")).toBeInTheDocument();
    expect(screen.getByText("Ta sesja")).toBeInTheDocument();
    expect(view.container.querySelector(".current-vehicle-results")?.textContent).toContain("2200");
    expect(view.container.querySelector(".current-vehicle-results")?.textContent).toContain("3300");
    expect(view.container.querySelector(".norm-delta")).toBeNull();
    expect(view.container.querySelector(".delta-above, .delta-below")).toBeNull();
  });

  it("distinguishes zero earlier battles without hiding current single-vehicle results", () => {
    const view = render(<SessionBaselinePanel comparison={sessionComparison("single_vehicle", 0)} language="en"/>);
    expect(screen.getByText("No earlier battles.")).toBeInTheDocument();
    expect(view.container.querySelector(".current-vehicle-results")?.textContent).toMatch(/WN8.*2,200/);
    expect(view.container.querySelector(".current-vehicle-results")?.textContent).toMatch(/Avg damage.*3,300/);
    expect(view.container.querySelector(".norm-delta")).toBeNull();
  });

  it("keeps mixed-session current values visible and suppresses deltas below ten battles", () => {
    const view = render(<SessionBaselinePanel comparison={sessionComparison("multi_vehicle", 1)} language="en"/>);
    expect(screen.getByText("Session used 2 vehicles.")).toBeInTheDocument();
    expect(screen.getAllByText("Too few earlier battles to compare · 1/10.")).toHaveLength(2);
    expect(view.container.textContent).toContain("This session: WN8 2,200 · Damage 3,300");
    expect(view.container.textContent).not.toContain("+10%");
    expect(view.container.querySelector(".norm-delta")).toBeNull();
  });

  it("keeps mixed-session current values visible with no previous battles and no empty result", () => {
    const view = render(<SessionBaselinePanel comparison={sessionComparison("multi_vehicle", 0)} language="en"/>);
    expect(screen.getAllByText("No earlier battles.")).toHaveLength(2);
    expect(view.container.textContent).toContain("This session: WN8 2,200 · Damage 3,300");
    expect(view.container.textContent).not.toContain("WN8 — · Damage —");
  });

  it("shows mixed-session deltas only for comparable vehicles and expands a full table on demand", () => {
    const view = render(<SessionBaselinePanel comparison={sessionComparison("multi_vehicle", 18)} language="en"/>);
    expect(view.container.querySelectorAll(".compact-deltas")).toHaveLength(2);
    expect(screen.getAllByText("Preliminary sample · 18 battles")).toHaveLength(2);
    expect(view.container.querySelector(".compact-vehicle-comparison[open]")).toBeNull();
    fireEvent.click(screen.getByText("Tank One").closest("summary")!);
    expect(view.container.querySelector(".compact-vehicle-comparison[open] .session-norm-table")).not.toBeNull();
  });

  it("uses natural Polish and English copy", () => {
    const view = render(<BaselinePanel presentation={vehiclePresentation(18)} language="pl"/>);
    expect(screen.getByText("Wstępna norma na tym czołgu")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Więcej statystyk" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("button", { name: "Metodologia i jakość danych" })).toHaveAttribute("aria-expanded", "false");
    view.rerender(<BaselinePanel presentation={vehiclePresentation(18)} language="en"/>);
    expect(screen.getByText("Preliminary norm on this vehicle")).toBeInTheDocument();
    expect(document.body.textContent?.toLowerCase()).not.toMatch(/advice|challenge|porada/);
    view.rerender(<BaselinePanel presentation={vehiclePresentation(2)} language="pl"/>);
    expect(screen.getByText("Dotychczas · 2 kwalifikujące bitwy")).toBeInTheDocument();
  });
});
