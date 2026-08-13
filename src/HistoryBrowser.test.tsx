import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HistoryBrowser } from "./HistoryBrowser";
import type { AppSnapshot, BaselineScope, BaselineWindowResult, BattleHistoryItem, PlayerBaselinePresentation, SessionWn8Presentation, VehicleBaselinePresentation, VehicleHistoryOverview, VehicleHistoryReport } from "./types";

const mocks = vi.hoisted(() => ({ battleHistory: vi.fn(), vehicleHistoryOverview: vi.fn(), vehicleHistoryReport: vi.fn(), playerBaseline: vi.fn(), vehicleBaseline: vi.fn(), challengeHistory: vi.fn(), performanceTrends: vi.fn() }));
vi.mock("./api", () => ({ api: mocks }));

const exclusions = { partialOrIncomplete: 0, unsupportedFeatureSchema: 0, vehicleIdConflict: 0, missingVehicleId: 0, vehicleNotInExpectedValues: 0, missingDamage: 0, missingFrags: 0, missingSpots: 0, missingDefense: 0, missingResult: 0, invalidNumericInput: 0 };
const emptyPace = {context:null,reason:null,resolverVersion:null,finishReasonRaw:null,battleTypeRaw:null,bonusTypeRaw:null,initialTeam1Size:null,initialTeam2Size:null,destroyedTeam1Score:null,destroyedTeam2Score:null};
const pace = (context: NonNullable<BattleHistoryItem["battlePace"]["context"]>, reason: BattleHistoryItem["battlePace"]["reason"] = null) => ({
  ...emptyPace,
  context,
  reason,
  resolverVersion: "battle-pace-context-v1",
  finishReasonRaw: 1,
  battleTypeRaw: 1,
  bonusTypeRaw: 1,
  initialTeam1Size: 15,
  initialTeam2Size: 15,
  destroyedTeam1Score: context === "obvious_steamroll" ? 15 : 4,
  destroyedTeam2Score: context === "obvious_steamroll" ? 1 : 15,
});
const wn8 = (value: number | null, eligible = value === null ? 0 : 1, total = 1): SessionWn8Presentation => ({ state: value === null ? "unavailable" : "available", value, eligibleBattles: eligible, totalBattles: total, coverageRatio: total ? eligible / total : 0, exclusions, formulaVersion: "wn8-standard-v1", snapshotSourceVersion: value === null ? null : "2026-07-10", snapshotSha256: value === null ? null : "safe", unavailableReason: value === null ? "no_eligible_battles" : null });
const snapshot = (): AppSnapshot => ({
  configured: true, onboardingComplete: true, inactivityMinutes: 60, hasApiKey: false, profile: null,
  sourceStatus: { configured: true, active: true, paused: false, gameRootDisplay: "World_of_Tanks_EU", lastReplayAt: null, parserState: "ready", clientVersion: null, partialMode: false, message: null },
  advancedStatus: { hasWgApplicationId: false, xvmEnabled: false, xvmLastUpdatedAt: null }, activeSession: null, recentBattles: [],
  recentSessions: [{ id: "session", startedAt: 2_000, lastBattleAt: 2_000, endedAt: 3_000, status: "ended", battleCount: 2, analyzedBattleCount: 1 }],
  wn8Presentation: { session: null, battles: [], historicalSessions: [{ sessionId: "session", wn8: wn8(2_049, 1, 2) }], expectedValues: { availability: "available", source: "xvm_wargaming", sourceVersion: "2026-07-10", sha256: "safe", downloadedAt: 1, vehicleCount: 500, lastAttemptAt: 1, lastSuccessAt: 1, lastErrorCode: null, updateInProgress: false } },
  activeChallenge: null,
  latestFinishedChallenge: null,
});
const item = (id: string, time: number, vehicleId = 1, available = true): BattleHistoryItem => ({ battleId: id, sessionId: null, sessionStartedAt: null, sessionStatus: null, vehicleId, vehicleKey: `vehicle-${vehicleId}`, tankName: `Tank ${vehicleId}`, mapName: "Cliff", mapKey: "18_cliff", battleTime: time, outcome: "victory", battlePace: emptyPace, durationSeconds: null, damage: 2_000, assist: 300, frags: 2, xp: 1_000, survived: true, dataQuality: available ? "full" : "partial", wn8: { battleId: id, state: available ? "available" : "unavailable", value: available ? 2_049 : null, exclusionReason: available ? null : "partial_or_incomplete", formulaVersion: "wn8-standard-v1", snapshotSourceVersion: available ? "2026-07-10" : null } });
const resolvedClass = { vehicleId: 1, vehicleClass: "heavy_tank" as const, state: "resolved" as const, source: "wg_client_packed_catalog" as const, catalogSchemaVersion: 1, catalogSourceVersion: "v.2.3.1.0", catalogFingerprint: "safe", protocolSource: "externally_documented_and_runtime_validated" as const, vehicleKeyCrossCheck: "raw_exact" as const };
const overview = (): VehicleHistoryOverview => ({ unidentifiedBattleCount: 1, vehicles: [{ vehicleId: 1, vehicleKey: "vehicle-1", tankName: "Tank 1", vehicleClass: resolvedClass, totalBattles: 2, sessionCount: 1, firstBattleAt: 1_000, lastBattleAt: 2_000, winRate: 50, outcomeSampleSize: 2, averageDamage: 1_500, averageAssist: 200, averageFrags: 1, averageXp: 900, survivalRate: 50, wn8: wn8(1_800, 1, 2) }] });
const report = (): VehicleHistoryReport => ({ summary: overview().vehicles[0], sessions: [{ sessionId: "session", sessionStartedAt: 1_000, sessionStatus: "ended", battleCount: 1, winRate: 100, outcomeSampleSize: 1, averageDamage: 2_000, averageAssist: 300, wn8: wn8(2_049) }] });
const baselineWindow = (scope: BaselineScope, vehicleId: number | null, eligible = 18): BaselineWindowResult => ({ baselineVersion: "personal-baseline-v1", scope, window: "last100", cutoff: 3_000, vehicleId, candidateBattles: 20, eligibleBattles: eligible, coverageRatio: eligible / 20, confidence: "preliminary", firstBattleAt: 500, lastBattleAt: 2_500, wn8: wn8(1_800, eligible, 20), winRate: { value: 52, eligibleBattles: 19, candidateBattles: 20 }, survivalRate: { value: 40, eligibleBattles: 18, candidateBattles: 20 }, averageDamage: { value: 1_900, eligibleBattles: 19, candidateBattles: 20 }, averageAssist: { value: 250, eligibleBattles: 18, candidateBattles: 20 }, averageFrags: { value: 1.1, eligibleBattles: 18, candidateBattles: 20 }, averageXp: { value: 900, eligibleBattles: 17, candidateBattles: 20 }, normalized: { damage: 1.1, frags: 1, spots: 0.9, defense: 1.2, win: 1.05 }, formulaVersion: "wn8-standard-v1", snapshotSourceVersion: "2026-07-10", snapshotSha256: "safe" });
const playerBaseline = (): PlayerBaselinePresentation => ({ baselineVersion: "personal-baseline-v1", cutoff: 3_000, windows: [baselineWindow("player", null)] });
const vehicleBaseline = (): VehicleBaselinePresentation => ({ baselineVersion: "personal-baseline-v1", cutoff: 3_000, vehicleId: 1, vehicleKey: "vehicle-1", tankName: "Tank 1", windows: [baselineWindow("vehicle", 1)] });

describe("History Browser", () => {
  beforeEach(() => {
    mocks.vehicleHistoryOverview.mockResolvedValue(overview());
    mocks.vehicleHistoryReport.mockResolvedValue(report());
    mocks.playerBaseline.mockResolvedValue(playerBaseline());
    mocks.vehicleBaseline.mockResolvedValue(vehicleBaseline());
    mocks.battleHistory.mockResolvedValue({ items: [item("new", 2_000), item("old", 1_000, 2, false)], nextCursor: null });
    mocks.challengeHistory.mockResolvedValue({ items: [], nextOffset: null });
    mocks.performanceTrends.mockResolvedValue({ version: "performance-trend-v1", range: "last10", scope: { kind: "vehicle", vehicleId: 1 }, currentBattleCount: 0, previousBattleCount: 0, metrics: [], highlight: null, lowlight: null, generatedAt: 3_000 });
  });
  afterEach(() => { cleanup(); vi.clearAllMocks(); });

  it("shows accessible tabs and keeps the sessions view free of the global norm", async () => {
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    await waitFor(() => expect(mocks.playerBaseline).toHaveBeenCalled());
    expect(screen.getAllByRole("tab").map(tab => tab.textContent)).toEqual(["Sessions", "Battles", "Vehicles"]);
    expect(screen.getByRole("tab", { name: "Sessions" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("Ended · 2 battles")).toBeInTheDocument();
    expect(screen.getByLabelText("WN8 2,049, Great")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "History summary" })).toBeInTheDocument();
    expect(screen.getByText("Best session WN8")).toBeInTheDocument();
    expect(screen.getByText("Session date")).toBeInTheDocument();
    expect(document.querySelectorAll(".history-summary-rail > span")).toHaveLength(3);
    expect(document.querySelector(".player-norm")).toBeNull();
  });

  it("keeps backend order, sends filters, paginates, and keeps unavailable WN8 neutral", async () => {
    mocks.battleHistory.mockImplementation(async filter => filter.cursor ? { items: [item("older", 500)], nextCursor: null } : { items: [item("new", 2_000), item("old", 1_000, 2, false)], nextCursor: { battleTime: 1_000, battleId: "old" } });
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Battles" }));
    await waitFor(() => expect(document.querySelectorAll(".history-battle-row")).toHaveLength(2));
    expect(document.querySelector(".player-norm")).toBeNull();
    const rows = document.querySelectorAll(".history-battle-row .battle-identity strong");
    expect(Array.from(rows).map(row => row.textContent)).toEqual(["Tank 1", "Tank 2"]);
    expect(screen.getByLabelText("WN8 N/A, Unavailable")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Load more" }));
    await waitFor(() => expect(mocks.battleHistory).toHaveBeenCalledWith(expect.objectContaining({ cursor: { battleTime: 1_000, battleId: "old" } })));
    await waitFor(() => expect(document.querySelectorAll(".history-battle-row")).toHaveLength(3));
    fireEvent.change(screen.getByLabelText("Vehicles"), { target: { value: "1" } });
    await waitFor(() => expect(mocks.battleHistory).toHaveBeenLastCalledWith(expect.objectContaining({ vehicleId: 1, cursor: null })));
    fireEvent.change(screen.getByLabelText("All data qualities"), { target: { value: "full" } });
    await waitFor(() => expect(mocks.battleHistory).toHaveBeenLastCalledWith(expect.objectContaining({ vehicleId: 1, dataQuality: "full", cursor: null })));
    fireEvent.change(screen.getByLabelText("Date from"), { target: { value: "2026-07-01" } });
    await waitFor(() => expect(mocks.battleHistory).toHaveBeenLastCalledWith(expect.objectContaining({ dateFrom: expect.any(Number), cursor: null })));
    expect(document.body.textContent).not.toContain(".wotreplay");
  });

  it("opens a vehicle report with vehicle-only session metrics and paged battles", async () => {
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Vehicles" }));
    const card = await screen.findByRole("button", { name: /Tank 1/ });
    fireEvent.click(card);
    await screen.findByRole("dialog", { name: "Vehicle history" });
    expect(screen.getByText("Sessions with this vehicle")).toBeInTheDocument();
    expect(screen.getByText("Ended · 1 battle")).toBeInTheDocument();
    expect(screen.getByText("Battles with this vehicle")).toBeInTheDocument();
    expect(screen.getAllByText("Heavy tank").length).toBeGreaterThan(0);
    expect(screen.getByText("Preliminary norm on this vehicle")).toBeInTheDocument();
    expect(within(screen.getByRole("dialog", { name: "Vehicle history" })).getByText("Preliminary sample · 18 battles")).toBeInTheDocument();
    await waitFor(() => expect(mocks.battleHistory).toHaveBeenCalledWith(expect.objectContaining({ vehicleId: 1 })));
  });

  it("shows the compact global norm only on the Vehicles tab", async () => {
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    await waitFor(() => expect(mocks.playerBaseline).toHaveBeenCalled());
    expect(document.querySelector(".player-norm")).toBeNull();
    fireEvent.click(screen.getByRole("tab", { name: "Vehicles" }));
    expect(await screen.findByText("Preliminary norm")).toBeInTheDocument();
    expect(screen.getAllByRole("tab").map(tab => tab.textContent)).toEqual(["Sessions", "Battles", "Vehicles"]);
    expect(screen.getByText("Preliminary sample · 18 battles")).toBeInTheDocument();
    expect(screen.queryByText("Normalized defense")).not.toBeInTheDocument();
  });

  it("contains the Polish and English history labels", () => {
    const { rerender } = render(<HistoryBrowser snapshot={snapshot()} language="pl" onOpenSession={vi.fn()}/>);
    expect(screen.getByRole("tab", { name: "Czołgi" })).toBeInTheDocument();
    rerender(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    expect(screen.getByRole("tab", { name: "Vehicles" })).toBeInTheDocument();
  });

  it("shows a localized unknown class and never exposes the technical enum", async () => {
    const unknown = overview();
    unknown.vehicles[0].vehicleClass = { ...resolvedClass, vehicleClass: "unknown", state: "unknown", source: "unknown" };
    mocks.vehicleHistoryOverview.mockResolvedValue(unknown);
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Vehicles" }));
    expect(await screen.findByText("Unknown class")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("heavy_tank");
    expect(document.body.textContent).not.toContain("catalog_unavailable");
  });

  it("uses the canonical presentation helper for battle, vehicle and report names", async () => {
    const technical = "usa-A179_Black_Rock";
    const technicalOverview = overview();
    technicalOverview.vehicles[0] = { ...technicalOverview.vehicles[0], tankName: null, vehicleKey: technical };
    const technicalReport = report();
    technicalReport.summary = technicalOverview.vehicles[0];
    mocks.vehicleHistoryOverview.mockResolvedValue(technicalOverview);
    mocks.vehicleHistoryReport.mockResolvedValue(technicalReport);
    mocks.battleHistory.mockResolvedValue({ items: [{ ...item("new", 2_000), tankName: null, vehicleKey: technical }], nextCursor: null });
    const view = render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Battles" }));
    expect(await screen.findByText("Black Rock")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Vehicles" }));
    const vehicle = await screen.findByRole("button", { name: /Black Rock/ });
    fireEvent.click(vehicle);
    await waitFor(() => expect(mocks.vehicleHistoryReport).toHaveBeenCalledWith(1));
    const dialog = await screen.findByRole("dialog", { name: "Vehicle history" });
    await waitFor(() => expect(within(dialog).getAllByText("Black Rock").length).toBeGreaterThanOrEqual(2));
    expect(view.container.textContent).not.toContain(technical);
  });

  it("renders draw and unknown outcomes explicitly without negative draw styling", async () => {
    mocks.battleHistory.mockResolvedValue({
      items: [
        { ...item("draw", 2_000), outcome: "draw" },
        { ...item("unknown", 1_000), outcome: "unknown" },
      ],
      nextCursor: null,
    });
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Battles" }));
    await waitFor(() => expect(document.querySelectorAll(".history-battle-row")).toHaveLength(2));

    expect(screen.getByText("Draw")).toHaveClass("result-draw");
    expect(screen.getByText("Unknown result")).toHaveClass("result-unknown");
    expect(screen.getByText("Draw")).not.toHaveClass("result-loss");
    expect(document.body.textContent).not.toContain("unknown_result");
  });

  it("shows separate outcome and pace badges while keeping standard and unknown off the list", async () => {
    mocks.battleHistory.mockResolvedValue({
      items: [
        { ...item("obvious", 4_000), outcome: "defeat", battlePace: pace("obvious_steamroll"), durationSeconds: 179 },
        { ...item("borderline", 3_000), battlePace: pace("borderline_steamroll"), durationSeconds: 205 },
        { ...item("standard", 2_000), battlePace: pace("standard"), durationSeconds: 500 },
        { ...item("unknown", 1_000), battlePace: pace("unknown", "unsupported_finish_reason"), durationSeconds: 191 },
      ],
      nextCursor: null,
    });
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Battles" }));
    await waitFor(() => expect(document.querySelectorAll(".history-battle-row")).toHaveLength(4));

    expect(screen.getByText("Defeat")).toHaveClass("result-loss");
    expect(screen.getByText("Obvious steamroll")).toHaveClass("battle-pace-badge");
    expect(screen.getByText("Possible steamroll")).toHaveClass("battle-pace-badge");
    expect(screen.getByText("Obvious steamroll").querySelector("[aria-hidden=true]")).toHaveTextContent("◆");
    expect(screen.queryByText("Standard under v1 criteria")).not.toBeInTheDocument();
    expect(screen.queryByText("Pace context unavailable")).not.toBeInTheDocument();

    const rows = document.querySelectorAll(".history-battle-row");
    fireEvent.click(rows[2]);
    const standardDialog = screen.getByRole("dialog", { name: "Battle pace context" });
    expect(within(standardDialog).getByText("Standard under v1 criteria")).toBeInTheDocument();
    fireEvent.click(within(standardDialog).getByRole("button", { name: "Close" }));
    fireEvent.click(rows[3]);
    const unknownDialog = screen.getByRole("dialog", { name: "Battle pace context" });
    expect(within(unknownDialog).getByText("Pace context unavailable")).toBeInTheDocument();
    expect(within(unknownDialog).getByText("Finish reason is outside the supported v1 scope.")).toBeInTheDocument();
  });

  it("localizes obvious and borderline pace labels in Polish", async () => {
    mocks.battleHistory.mockResolvedValue({
      items: [
        { ...item("obvious-pl", 2_000), battlePace: pace("obvious_steamroll") },
        { ...item("borderline-pl", 1_000), battlePace: pace("borderline_steamroll") },
      ],
      nextCursor: null,
    });
    render(<HistoryBrowser snapshot={snapshot()} language="pl" onOpenSession={vi.fn()}/>);
    fireEvent.click(screen.getByRole("tab", { name: "Bitwy" }));
    expect(await screen.findByText("Ewidentny steamroll")).toBeInTheDocument();
    expect(screen.getByText("Możliwy steamroll")).toBeInTheDocument();
  });

  it("redirects the legacy challenges tab to the dedicated Goals screen", async () => {
    const onOpenGoals = vi.fn();
    render(<HistoryBrowser snapshot={snapshot()} language="en" onOpenSession={vi.fn()} initialTab="challenges" onOpenGoals={onOpenGoals}/>);
    await waitFor(() => expect(onOpenGoals).toHaveBeenCalledTimes(1));
    expect(screen.getAllByRole("tab").map(tab => tab.textContent)).toEqual(["Sessions", "Battles", "Vehicles"]);
  });
});
