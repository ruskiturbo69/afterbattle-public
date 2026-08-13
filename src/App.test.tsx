import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import { BattlePaceSummaryPanel } from "./BattlePaceUi";
import type { AppSnapshot, BattleHistoryItem, BattlePaceSummary, BattleView, Language, PerformanceTrendReport, Session, SessionBaselineComparison, SessionMetrics, Wn8Presentation } from "./types";
const emptyPace = {context:null,reason:null,resolverVersion:null,finishReasonRaw:null,battleTypeRaw:null,bonusTypeRaw:null,initialTeam1Size:null,initialTeam2Size:null,destroyedTeam1Score:null,destroyedTeam2Score:null};
const emptyPaceSummary = (totalBattles=0) => ({totalBattles,obviousSteamrolls:0,borderlineSteamrolls:0,standardBattles:0,unknownBattles:totalBattles,classifiedBattles:0,coverageRatio:0});
const paceSummary = (totalBattles:number,obviousSteamrolls:number,borderlineSteamrolls:number,standardBattles:number,unknownBattles:number):BattlePaceSummary => {
  const classifiedBattles=obviousSteamrolls+borderlineSteamrolls+standardBattles;
  return {totalBattles,obviousSteamrolls,borderlineSteamrolls,standardBattles,unknownBattles,classifiedBattles,coverageRatio:totalBattles===0?0:classifiedBattles/totalBattles};
};
const renderPaceSummary = (value:BattlePaceSummary,language:Language="pl") => {
  const view=render(<BattlePaceSummaryPanel summary={value} language={language}/>);
  const panel=view.container.querySelector("section");
  if(!panel)throw new Error("missing pace summary");
  return panel;
};

const mocks = vi.hoisted(() => ({
  snapshot: vi.fn(),
  sessionSummary: vi.fn(),
  refreshExpectedValues: vi.fn(),
  vehicleClassCatalogStatus: vi.fn(),
  refreshVehicleClassCatalog: vi.fn(),
  completeOnboarding: vi.fn(),
  resetOnboarding: vi.fn(),
  diagnostics: vi.fn(),
  detectInstallations: vi.fn(),
  configureLocal: vi.fn(),
  importLocalHistory: vi.fn(),
  sessionBaselineComparison: vi.fn(),
  playerBaseline: vi.fn(),
  vehicleBaseline: vi.fn(),
  challengeSuggestions: vi.fn(),
  startVehicleChallenge: vi.fn(),
  abandonActiveChallenge: vi.fn(),
  performanceTrends: vi.fn(),
  battleHistory: vi.fn(),
  challengeHistory: vi.fn(),
  attemptsConversionSession: vi.fn(),
  attemptsConversionRecent: vi.fn(),
}));

vi.mock("./api", () => ({
  AppCommandError: class AppCommandError extends Error {
    code = "mock_error";
  },
  api: {
    snapshot: mocks.snapshot,
    sessionSummary: mocks.sessionSummary,
    refreshExpectedValues: mocks.refreshExpectedValues,
    vehicleClassCatalogStatus: mocks.vehicleClassCatalogStatus,
    refreshVehicleClassCatalog: mocks.refreshVehicleClassCatalog,
    completeOnboarding: mocks.completeOnboarding,
    resetOnboarding: mocks.resetOnboarding,
    diagnostics: mocks.diagnostics,
    detectInstallations: mocks.detectInstallations,
    configureLocal: mocks.configureLocal,
    importLocalHistory: mocks.importLocalHistory,
    sessionBaselineComparison: mocks.sessionBaselineComparison,
    playerBaseline: mocks.playerBaseline,
    vehicleBaseline: mocks.vehicleBaseline,
    challengeSuggestions: mocks.challengeSuggestions,
    startVehicleChallenge: mocks.startVehicleChallenge,
    abandonActiveChallenge: mocks.abandonActiveChallenge,
    performanceTrends: mocks.performanceTrends,
    battleHistory: mocks.battleHistory,
    challengeHistory: mocks.challengeHistory,
    attemptsConversionSession: mocks.attemptsConversionSession,
    attemptsConversionRecent: mocks.attemptsConversionRecent,
  },
}));

const session = (battleCount: number, analyzedBattleCount = battleCount): Session => ({
  id: "active-session",
  startedAt: 1_700_000_000_000,
  lastBattleAt: 1_700_000_000_000 + battleCount * 60_000,
  endedAt: null,
  status: "active",
  battleCount,
  analyzedBattleCount,
});

const battles = (upgraded = false): BattleView[] =>
  Array.from({ length: 30 }, (_, index) => ({
    battle: {
      arenaId: `battle-${index}`,
      arenaUniqueId: null,
      battleTime: 1_700_000_000_000 + index,
      battleTimeSource: null,
      vehicleKey: "vehicle",
      wgTankId: null,
      tankName: "Vehicle",
      mapName: "Map",
      mapKey: null,
      battleType: "ctf",
      gameplayId: null,
      sourceKind: "replay",
      dataQuality: index === 1 || (upgraded && index === 0) ? "full" : "partial",
      parserVersion: 2,
      featureSchemaVersion: null,
      gameVersion: "2.3.0.1",
      dataCompleteness: "metadata_only",
      replaySource: "replay_metadata",
      parserErrorCode: null,
      outcome: "unknown",
      battlePace: emptyPace,
      playerTeam: null,
      winnerTeamRaw: null,
      damage: index === 1 ? 6_568 : upgraded && index === 0 ? 3_022 : null,
      assist: null,
      assistSpotting: null,
      assistTracking: null,
      assistStun: null,
      blocked: null,
      damageReceived: null,
      frags: null,
      spots: null,
      shots: null,
      hits: null,
      penetrations: null,
      defensePoints: null,
      movingAvgDamage: null,
      damageRating: null,
      survived: null,
      xp: null,
      originalXp: null,
      durationSeconds: null,
      wn8: null,
      wn8Estimated: false,
      wnx: null,
      sessionId: "active-session",
    },
    feedback: [],
  }));

const exclusions = {partialOrIncomplete:0,unsupportedFeatureSchema:0,vehicleIdConflict:0,missingVehicleId:0,vehicleNotInExpectedValues:0,missingDamage:0,missingFrags:0,missingSpots:0,missingDefense:0,missingResult:0,invalidNumericInput:0};
const attemptsReport = (scope:{type:"session";sessionId:string}|{type:"recent";window:10|30|100}={type:"session",sessionId:"active-session"}) => ({contractVersion:"attempts-conversion-v1" as const,scope,selectedBattles:0,eligibleBattles:0,ineligibleBattles:0,rawSums:{shots:0,directEnemyHits:0,directTeamHits:0,piercingEnemyHits:0,explosionHits:0,damageDealt:null},hitRate:{selectedBattles:0,eligibleBattles:0,contributingBattles:0,zeroDenominatorBattles:0,numeratorSum:0,denominatorSum:0,value:null},penetrationRate:{selectedBattles:0,eligibleBattles:0,contributingBattles:0,zeroDenominatorBattles:0,numeratorSum:0,denominatorSum:0,value:null},rejectionReasons:["partial_replay","results_provenance_missing","parser_too_old","unsupported_schema","unsupported_mode","invalid_team_structure","vehicle_class_catalog_unavailable","vehicle_class_unknown","vehicle_class_conflict","unsupported_vehicle_mechanics","missing_counters","counter_out_of_range","counter_conflict"].map(code=>({code,count:0}))});
const sessionWn8 = (battleCount: number) => ({state:"available" as const,value:2049.4,eligibleBattles:battleCount,totalBattles:battleCount,coverageRatio:1,exclusions,formulaVersion:"wn8-standard-v1",snapshotSourceVersion:"2026-07-10",snapshotSha256:"a".repeat(64),unavailableReason:null});
const wn8Presentation = (battleCount: number): Wn8Presentation => ({
  session: sessionWn8(battleCount),
  battles: battles().map((view,index)=>({battleId:view.battle.arenaId,state:index===0?"available":"unavailable",value:index===0?4330.2:null,exclusionReason:index===0?null:"partial_or_incomplete",formulaVersion:"wn8-standard-v1",snapshotSourceVersion:"2026-07-10"})),
  historicalSessions:[{sessionId:"active-session",wn8:sessionWn8(battleCount)}],
  expectedValues:{availability:"available",source:"xvm_wargaming",sourceVersion:"2026-07-10",sha256:"a".repeat(64),downloadedAt:1_700_000_000_000,vehicleCount:968,lastAttemptAt:1_700_000_000_000,lastSuccessAt:1_700_000_000_000,lastErrorCode:null,updateInProgress:false},
});
const reportBattles = (views: BattleView[]) => views.map((view,index)=>({battleId:view.battle.arenaId,state:index===0?"available" as const:"unavailable" as const,value:index===0?4330.2:null,exclusionReason:index===0?null:"partial_or_incomplete" as const,formulaVersion:"wn8-standard-v1",snapshotSourceVersion:"2026-07-10"}));
const sessionReport = (value: Session, views: BattleView[], wn8: Wn8Presentation["session"]=sessionWn8(views.length)) => ({session:value,metrics:metrics(views.length),feedback:[],wn8:wn8!,battles:views,battleWn8:reportBattles(views),battlePace:emptyPaceSummary(views.length)});
const noComparableBaseline = (sessionId: string): SessionBaselineComparison => ({ baselineVersion: "personal-baseline-v1", sessionId, cutoff: 1_700_000_000_000, kind: "no_comparable_battles", sessionBattles: 0, globalBaseline: {} as SessionBaselineComparison["globalBaseline"], globalWn8: {} as SessionBaselineComparison["globalWn8"], globalNormalized: {} as SessionBaselineComparison["globalNormalized"], vehicles: [], insights: { version: "session-deviation-v1", state: "unavailable", summaries: [], unavailableReason: "no_comparable_battles" } });

const snapshot = (battleCount: number, upgraded = false, wn8 = wn8Presentation(battleCount)): AppSnapshot => ({
  configured: true,
  onboardingComplete: true,
  inactivityMinutes: 60,
  hasApiKey: false,
  profile: null,
  sourceStatus: {
    configured: true,
    active: true,
    paused: false,
    gameRootDisplay: "World_of_Tanks_EU",
    lastReplayAt: 1_700_000_000_000,
    parserState: "waiting",
    clientVersion: "2.3.0.1",
    partialMode: true,
    message: null,
  },
  advancedStatus: {
    hasWgApplicationId: false,
    xvmEnabled: false,
    xvmLastUpdatedAt: null,
  },
  activeSession: session(battleCount, upgraded ? 2 : 1),
  recentBattles: battles(upgraded),
  recentSessions: [session(battleCount, upgraded ? 2 : 1)],
  wn8Presentation: wn8,
  activeChallenge: null,
  latestFinishedChallenge: null,
});

const trendReport = (currentBattleCount: number, previousBattleCount: number): PerformanceTrendReport => {
  const previousReady = previousBattleCount >= 10;
  const metric = { metric: "wn8" as const, currentValue: currentBattleCount ? 2_049 : null, previousValue: previousReady ? 1_900 : null, absoluteDelta: previousReady ? 149 : null, relativeDelta: previousReady ? 7.8 : null, percentagePointDelta: null, direction: previousReady ? "up" as const : "unavailable" as const, currentSampleSize: currentBattleCount, previousSampleSize: previousBattleCount, currentCoverage: currentBattleCount ? 1 : 0, previousCoverage: previousBattleCount ? 1 : 0, meaningful: previousReady, points: currentBattleCount ? [{ ordinal: 1, battleTime: Date.UTC(2026, 6, 12), value: 2_049, sampleSize: currentBattleCount, coverage: 1, vehicleId: null }] : [] };
  return { version: "performance-trend-v1", range: "last10", scope: { kind: "global" }, currentBattleCount, previousBattleCount, metrics: [metric], highlight: previousReady ? { metric: "wn8", direction: "up", currentValue: 2_049, previousValue: 1_900, delta: 7.8, normalizedStrength: 1 } : null, lowlight: null, generatedAt: Date.UTC(2026, 6, 12) };
};

const metrics = (battleCount: number): SessionMetrics => ({
  battles: battleCount,
  analyzedBattles: battleCount,
  wins: 0,
  winRate: null,
  outcomeSampleSize: 0,
  averageDamage: null,
  damageSampleSize: 0,
  averageAssist: null,
  assistSampleSize: 0,
  averageBlocked: null,
  averageFrags: null,
  averageXp: null,
  xpSampleSize: 0,
  survivalRate: null,
  survivalSampleSize: 0,
  averageWn8: null,
  averageWnx: null,
});

describe("active session refresh", () => {
  let intervalTick: () => void;

  const flush = async () => {
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
  };
  const openSession = async () => {
    fireEvent.click(screen.getByRole("button", { name: /^(Session|Sesja)$/ }));
    await flush();
  };

  beforeEach(() => {
    localStorage.clear();
    localStorage.setItem("afterbattle-language", "en");
    mocks.snapshot.mockReset();
    mocks.sessionSummary.mockReset();
    mocks.sessionSummary.mockResolvedValue(sessionReport(session(0,0),[]));
    mocks.refreshExpectedValues.mockReset();
    mocks.vehicleClassCatalogStatus.mockReset();
    mocks.refreshVehicleClassCatalog.mockReset();
    mocks.completeOnboarding.mockReset();mocks.completeOnboarding.mockResolvedValue(undefined);
    mocks.resetOnboarding.mockReset();mocks.resetOnboarding.mockResolvedValue(undefined);
    mocks.diagnostics.mockReset();mocks.diagnostics.mockResolvedValue('{"schemaVersion":1}');
    mocks.detectInstallations.mockReset();mocks.detectInstallations.mockResolvedValue([]);
    mocks.configureLocal.mockReset();mocks.configureLocal.mockResolvedValue(undefined);
    mocks.importLocalHistory.mockReset();mocks.importLocalHistory.mockResolvedValue({scanned:0,imported:0,duplicates:0,partial:0});
    mocks.sessionBaselineComparison.mockReset();mocks.sessionBaselineComparison.mockResolvedValue(noComparableBaseline("active-session"));
    mocks.playerBaseline.mockReset();mocks.playerBaseline.mockResolvedValue(null);
    mocks.vehicleBaseline.mockReset();mocks.vehicleBaseline.mockResolvedValue(null);
    mocks.challengeSuggestions.mockReset();mocks.challengeSuggestions.mockResolvedValue({suggestions:[],unavailableReason:"insufficient_data"});
    mocks.startVehicleChallenge.mockReset();
    mocks.abandonActiveChallenge.mockReset();
    mocks.performanceTrends.mockReset();
    mocks.performanceTrends.mockResolvedValue({version:"performance-trend-v1",range:"last10",scope:{kind:"global"},currentBattleCount:0,previousBattleCount:0,metrics:[],highlight:null,lowlight:null,generatedAt:1_700_000_000_000});
    mocks.battleHistory.mockReset();mocks.battleHistory.mockResolvedValue({items:[],nextCursor:null});
    mocks.challengeHistory.mockReset();mocks.challengeHistory.mockResolvedValue({items:[],nextOffset:null});
    mocks.attemptsConversionSession.mockReset();mocks.attemptsConversionSession.mockResolvedValue(attemptsReport());
    mocks.attemptsConversionRecent.mockReset();mocks.attemptsConversionRecent.mockImplementation(async(window:10|30|100)=>attemptsReport({type:"recent",window}));
    mocks.refreshExpectedValues.mockResolvedValue({outcome:"unchanged",status:wn8Presentation(3).expectedValues});
    const vehicleClassStatus={availability:"available" as const,sourceVersion:"v.2.3.1.0",vehicleCount:1211,invalidRecordCount:9,unresolvedCurrentVehicleCount:0,conflictCurrentVehicleCount:0,lastAttemptAt:1_700_000_000_000,lastSuccessAt:1_700_000_000_000,lastErrorCode:null,updateInProgress:false,protocolSource:"externally_documented_and_runtime_validated" as const};
    mocks.vehicleClassCatalogStatus.mockResolvedValue(vehicleClassStatus);
    mocks.refreshVehicleClassCatalog.mockResolvedValue({outcome:"unchanged",status:vehicleClassStatus});
    vi.stubGlobal("setInterval", (callback: () => void) => {
      intervalTick = callback;
      return 1;
    });
    vi.stubGlobal("clearInterval", vi.fn());
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("opens Start by default with the requested navigation order and an active-session signal", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    render(<App/>);
    await flush();
    expect(screen.getByRole("heading", { name: "Welcome back" })).toBeInTheDocument();
    const navigation = screen.getByRole("navigation");
    expect([...navigation.querySelectorAll("button")].map(button => button.textContent?.replace(/^\d+/, ""))).toEqual(["Start", "Session", "Goals", "History", "Privacy", "Settings"]);
    expect(screen.getByRole("button", { name: /Start/ })).toHaveAttribute("aria-current", "page");
    expect(screen.getByText("Active · 3 battles")).toBeInTheDocument();
    expect(document.querySelectorAll(".page-header .primary")).toHaveLength(1);
    expect(document.querySelectorAll("aside nav .ui-icon")).toHaveLength(6);
    expect(document.querySelector(".nav-index")).toBeNull();
    expect(document.querySelectorAll(".home-summary-grid > *")).toHaveLength(3);
    expect(document.querySelector(".home-dashboard-grid > .home-trend-panel")).toBeInTheDocument();
    expect(document.querySelector(".home-dashboard-grid > .home-side-stack")).toBeInTheDocument();
  });

  it("keeps the attempts and conversion card on Session and passes only the active session id", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    render(<App/>);
    await flush();
    expect(mocks.attemptsConversionSession).not.toHaveBeenCalled();
    await openSession();
    await waitFor(() => expect(mocks.attemptsConversionSession).toHaveBeenCalledWith("active-session"));
    expect(screen.getByRole("heading", { name: "Attempts and conversion" })).toBeInTheDocument();
  });

  it("adapts Start instead of reserving fake metrics for fresh, partial and complete history", async () => {
    const fresh = snapshot(0);
    fresh.recentSessions = [fresh.activeSession!];
    mocks.snapshot.mockResolvedValue(fresh);
    const view = render(<App/>);
    await flush();
    expect(view.container.querySelectorAll(".home-fresh-start")).toHaveLength(1);
    expect(view.container.querySelector(".home-summary-grid")).toBeNull();
    expect(view.container.querySelector(".home-dashboard-grid")).toBeNull();

    cleanup();
    mocks.snapshot.mockResolvedValue(snapshot(7));
    mocks.performanceTrends.mockResolvedValue(trendReport(7, 3));
    render(<App/>);
    await flush();
    expect(screen.getAllByText("Comparison readiness").length).toBeGreaterThan(0);
    expect(screen.getByText("Current 7/10 · previous 3/10")).toBeInTheDocument();
    expect(screen.queryByText("Best trend")).not.toBeInTheDocument();
    expect(screen.queryByText("Weakest trend")).not.toBeInTheDocument();

    cleanup();
    mocks.snapshot.mockResolvedValue(snapshot(10));
    mocks.performanceTrends.mockResolvedValue(trendReport(10, 10));
    render(<App/>);
    await flush();
    expect(screen.getByText("Best trend")).toBeInTheDocument();
    expect(screen.getByText("Weakest trend")).toBeInTheDocument();
    expect(screen.queryByText("Comparison readiness")).not.toBeInTheDocument();
  });

  it("shows the manual-session CTA without an active session and keeps Goals separate from History", async () => {
    const idle = snapshot(0);
    idle.activeSession = null;
    idle.recentSessions = [];
    idle.wn8Presentation.session = null;
    mocks.snapshot.mockResolvedValue(idle);
    render(<App/>);
    await flush();
    expect(screen.getByRole("button", { name: "Start session manually" })).toHaveClass("primary");
    fireEvent.click(screen.getByRole("button", { name: /Goals/ }));
    expect(screen.getByRole("heading", { name: "Goals" })).toBeInTheDocument();
    expect(screen.getByText("No active goal")).toBeInTheDocument();
    expect(screen.getByText(/Requires at least 30 earlier battles/)).toBeInTheDocument();
    expect(document.querySelector(".goal-empty-card .empty-state")).toBeNull();
    expect(screen.getByRole("heading", { name: "How goals work" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /History/ }));
    expect(screen.getAllByRole("tab").map(tab => tab.textContent)).toEqual(["Sessions", "Battles", "Vehicles"]);
  });

  it("keeps Start usable when the optional trend and recent-battle modules fail", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    mocks.performanceTrends.mockRejectedValue(new Error("private backend detail"));
    mocks.battleHistory.mockRejectedValue(new Error("private replay detail"));
    render(<App/>);
    await flush();
    expect(screen.getByRole("heading", { name: "Welcome back" })).toBeInTheDocument();
    expect(screen.getByText("Trends are temporarily unavailable.")).toBeInTheDocument();
    expect(document.querySelector(".home-recent")).toBeNull();
    expect(document.body.textContent).not.toContain("private backend detail");
    expect(document.body.textContent).not.toContain("private replay detail");
  });

  it("uses the same friendly vehicle name on Start without exposing a replay key", async () => {
    const raw = "usa-A179_Black_Rock";
    const recent: BattleHistoryItem = { battleId: "private-id", sessionId: null, sessionStartedAt: null, sessionStatus: null, vehicleId: 42, vehicleKey: raw, tankName: null, mapName: "Cliff", mapKey: "18_cliff", battleTime: 1_700_000_000_000, outcome: "draw", battlePace: emptyPace, durationSeconds: null, damage: 2_000, assist: 100, frags: 1, xp: 900, survived: true, dataQuality: "full", wn8: { battleId: "private-id", state: "available", value: 2_049, exclusionReason: null, formulaVersion: "wn8-standard-v1", snapshotSourceVersion: "synthetic" } };
    mocks.snapshot.mockResolvedValue(snapshot(3));
    mocks.battleHistory.mockResolvedValue({ items: [recent], nextCursor: null });
    render(<App/>);
    await flush();
    expect(await screen.findByText("Black Rock")).toBeInTheDocument();
    expect(screen.getByText("Draw")).toHaveClass("result-draw");
    expect(document.body.textContent).not.toContain(raw);
  });

  it("reloads summary when battleCount grows while recent list stays capped", async () => {
    mocks.snapshot
      .mockResolvedValueOnce(snapshot(1))
      .mockResolvedValueOnce(snapshot(2));
    mocks.sessionSummary.mockImplementation(async () => ({
      session: session(mocks.sessionSummary.mock.calls.length),
      metrics: metrics(mocks.sessionSummary.mock.calls.length),
      feedback: [],
      wn8: sessionWn8(mocks.sessionSummary.mock.calls.length),
      battlePace: emptyPaceSummary(mocks.sessionSummary.mock.calls.length),
    }));

    render(<App />);
    await flush();
    await openSession();
    expect(mocks.sessionSummary).toHaveBeenCalledTimes(1);

    await act(async () => intervalTick());
    await flush();
    expect(mocks.snapshot).toHaveBeenCalledTimes(2);

    expect(mocks.sessionSummary).toHaveBeenCalledTimes(2);
  });

  it("reloads summary when a partial battle becomes full without changing battleCount", async () => {
    const before=wn8Presentation(3);before.session={...before.session!,value:1500,eligibleBattles:1,totalBattles:3,coverageRatio:1/3};before.battles[0]={...before.battles[0],state:"unavailable",value:null,exclusionReason:"partial_or_incomplete"};
    const after=wn8Presentation(3);after.session={...after.session!,value:2049,eligibleBattles:2,totalBattles:3,coverageRatio:2/3};
    mocks.snapshot
      .mockResolvedValueOnce(snapshot(3, false, before))
      .mockResolvedValueOnce(snapshot(3, true, after));
    mocks.sessionSummary.mockResolvedValue({
      session: session(3, 2),
      metrics: metrics(3),
      feedback: [],
      wn8: sessionWn8(3),
      battlePace: emptyPaceSummary(3),
    });

    render(<App />);
    await flush();
    await openSession();
    expect(mocks.sessionSummary).toHaveBeenCalledTimes(1);
    expect(screen.getByText("1,500")).toBeInTheDocument();
    expect(screen.getAllByLabelText(/WN8 N\/A/).length).toBeGreaterThan(0);

    await act(async () => intervalTick());
    await flush();

    expect(mocks.snapshot).toHaveBeenCalledTimes(2);
    expect(mocks.sessionSummary).toHaveBeenCalledTimes(2);
    expect(screen.getByText("2,049")).toBeInTheDocument();
    expect(screen.getByLabelText("WN8 4,330, Super unicum")).toBeInTheDocument();
  });

  it("shows available session and per-battle WN8 without substituting stored ratings", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    mocks.sessionSummary.mockResolvedValue({session:session(3),metrics:metrics(3),feedback:[],wn8:sessionWn8(3),battlePace:emptyPaceSummary(3)});
    render(<App />);
    await flush();
    await openSession();
    expect(screen.getByText("Current session")).toBeInTheDocument();
    expect(screen.getByText("Active")).toBeInTheDocument();
    expect(screen.getAllByText("Coverage")).toHaveLength(2);
    expect(screen.getByText("2,049")).toBeInTheDocument();
    expect(screen.getAllByText("3/3")).toHaveLength(2);
    expect(screen.queryByText("3/3 battles")).not.toBeInTheDocument();
    expect(screen.getByLabelText("WN8 4,330, Super unicum")).toBeInTheDocument();
    expect(screen.getAllByLabelText(/WN8 N\/A/).length).toBeGreaterThan(0);
    expect(mocks.sessionBaselineComparison).toHaveBeenCalledWith("active-session");
    expect(screen.getByText("This session vs your norm")).toBeInTheDocument();
  });

  it("shows partial coverage and never renders unavailable session WN8 as zero", async () => {
    const partial=wn8Presentation(3);partial.session={...partial.session!,eligibleBattles:2,totalBattles:3,coverageRatio:2/3};
    mocks.snapshot.mockResolvedValue(snapshot(3,false,partial));
    mocks.sessionSummary.mockResolvedValue({session:session(3),metrics:metrics(3),feedback:[],wn8:sessionWn8(3),battlePace:emptyPaceSummary(3)});
    const view=render(<App />);await flush();await openSession();
    expect(screen.getAllByText("2/3")).toHaveLength(2);
    expect(screen.queryByText("2/3 battles")).not.toBeInTheDocument();
    expect(screen.getByText("WN8 uses only eligible complete battles.")).toBeInTheDocument();
    const unavailable=wn8Presentation(3);unavailable.session={...unavailable.session!,state:"unavailable",value:null,eligibleBattles:0,coverageRatio:0,unavailableReason:"no_eligible_battles"};
    mocks.snapshot.mockResolvedValue(snapshot(3,false,unavailable));
    await act(async()=>intervalTick());await flush();
    expect(screen.getAllByText("N/A").length).toBeGreaterThan(0);
    expect(view.queryByText("WN8 0")).not.toBeInTheDocument();
  });

  it("shows neutral pace counts and explicit classification coverage without changing metrics", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    mocks.sessionSummary.mockResolvedValue({
      session: session(3),
      metrics: metrics(3),
      feedback: [],
      wn8: sessionWn8(3),
      battlePace: {
        totalBattles: 3,
        obviousSteamrolls: 1,
        borderlineSteamrolls: 1,
        standardBattles: 0,
        unknownBattles: 1,
        classifiedBattles: 2,
        coverageRatio: 2 / 3,
      },
    });

    render(<App />);
    await flush();
    await openSession();

    const panel = screen.getByRole("region", { name: "Battle pace context" });
    expect(within(panel).getByText("Classification coverage: 2/3")).toBeInTheDocument();
    expect(within(panel).getByText("2 of 2 classified battles had a one-sided pace. Obvious: 1, possible: 1.")).toBeInTheDocument();
    expect(within(panel).getByText("Classification was available for 2 of 3 battles.")).toBeInTheDocument();
    expect(within(panel).getByText("This is context only and does not change performance analysis.")).toBeInTheDocument();
    expect(panel.textContent).not.toMatch(/\bbecause\b|\bdue to\b/i);
    expect(screen.getByText("2,049")).toBeInTheDocument();
  });

  it("shows updating and offline cached expected-values states", async () => {
    const updating=wn8Presentation(3);updating.expectedValues={...updating.expectedValues,availability:"updating",updateInProgress:true};
    mocks.snapshot.mockResolvedValueOnce(snapshot(3,false,updating));
    mocks.sessionSummary.mockResolvedValue({session:session(3),metrics:metrics(3),feedback:[],wn8:sessionWn8(3),battlePace:emptyPaceSummary(3)});
    render(<App />);await flush();await openSession();
    expect(screen.getAllByText("WN8 data").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Updating").length).toBeGreaterThan(0);
    expect(screen.getAllByRole("button",{name:"Refresh WN8 data"}).some(button => button.hasAttribute("disabled"))).toBe(true);
    const offline=wn8Presentation(3);offline.expectedValues={...offline.expectedValues,lastErrorCode:"offline"};
    mocks.snapshot.mockResolvedValue(snapshot(3,false,offline));
    await act(async()=>intervalTick());await flush();
    expect(screen.getByText("Offline — using cached data")).toBeInTheDocument();
  });

  it("manual refresh invokes the existing command and reloads presentation", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    mocks.sessionSummary.mockResolvedValue({session:session(3),metrics:metrics(3),feedback:[],wn8:sessionWn8(3),battlePace:emptyPaceSummary(3)});
    render(<App />);await flush();
    fireEvent.click(screen.getByRole("button",{name:"Refresh WN8 data"}));
    await waitFor(()=>expect(mocks.refreshExpectedValues).toHaveBeenCalledTimes(1));
    await waitFor(()=>expect(mocks.snapshot).toHaveBeenCalledTimes(2));
  });

  it("shows historical WN8 in the list and the selected session modal", async () => {
    const historical={...session(3),id:"historical-session",status:"ended" as const,endedAt:1_700_000_300_000};
    const wn8=wn8Presentation(0);wn8.session={...sessionWn8(0),state:"unavailable",value:null,eligibleBattles:0,totalBattles:0,coverageRatio:0,unavailableReason:"no_eligible_battles"};wn8.historicalSessions=[{sessionId:historical.id,wn8:sessionWn8(3)}];
    const value={...snapshot(0,false,wn8),activeSession:session(0,0),recentSessions:[historical]};
    mocks.snapshot.mockResolvedValue(value);
    mocks.sessionBaselineComparison.mockResolvedValue(noComparableBaseline(historical.id));
    mocks.sessionSummary.mockImplementation(async(id:string)=>id===historical.id?{session:historical,metrics:metrics(3),feedback:[],wn8:sessionWn8(3),battlePace:emptyPaceSummary(3)}:{session:session(0,0),metrics:metrics(0),feedback:[],wn8:wn8.session!,battlePace:emptyPaceSummary(0)});
    render(<App/>);await flush();
    fireEvent.click(screen.getByRole("button",{name:/History/}));
    const historyViews=battles().slice(0,3).map((view,index)=>({ ...view,battle:{...view.battle,arenaId:`history-${index}`,sessionId:historical.id,tankName:`History vehicle ${index+1}`}}));
    mocks.sessionSummary.mockImplementation(async(id:string)=>id===historical.id?sessionReport(historical,historyViews):sessionReport(session(0,0),[],wn8.session!));
    const historyRating=screen.getByLabelText("WN8 2,049, Great");
    expect(historyRating).toBeInTheDocument();
    expect(screen.getByText("Ended · 3 battles")).toBeInTheDocument();
    expect(screen.queryByText(/\bended\b/)).not.toBeInTheDocument();
    expect(screen.getAllByText("3/3").length).toBeGreaterThan(0);
    fireEvent.click(historyRating.closest("button")!);
    await waitFor(()=>expect(mocks.sessionSummary).toHaveBeenCalledWith(historical.id));
    await flush();
    expect(screen.getByRole("heading",{name:"Session report"})).toBeInTheDocument();
    expect(screen.getAllByText("2,049").length).toBeGreaterThan(0);
    expect(screen.getAllByText("3/3").length).toBeGreaterThan(0);
    expect(screen.getByText("This session vs your norm")).toBeInTheDocument();
    expect(screen.queryByText("3/3 battles")).not.toBeInTheDocument();
    expect(screen.getByText("History Vehicle 1")).toBeInTheDocument();
    expect(screen.getByText("History Vehicle 2")).toBeInTheDocument();
    expect(screen.getByText("History Vehicle 3")).toBeInTheDocument();
    expect([...document.querySelectorAll(".report-battles .battle-identity strong")].map(node=>node.textContent)).toEqual(["History Vehicle 1","History Vehicle 2","History Vehicle 3"]);
  });

  it("shows N/A instead of zero for empty active and unavailable historical sessions", async () => {
    const historical={...session(1),id:"history-na",status:"ended" as const,endedAt:1_700_000_300_000};
    const unavailable={...sessionWn8(0),state:"unavailable" as const,value:null,eligibleBattles:0,totalBattles:0,coverageRatio:0,unavailableReason:"no_eligible_battles" as const};
    const historyUnavailable={...unavailable,totalBattles:1};
    const wn8=wn8Presentation(0);wn8.session=unavailable;wn8.historicalSessions=[{sessionId:historical.id,wn8:historyUnavailable}];
    mocks.snapshot.mockResolvedValue({...snapshot(0,false,wn8),activeSession:session(0,0),recentSessions:[historical]});
    mocks.sessionSummary.mockImplementation(async(id:string)=>id===historical.id?{session:historical,metrics:metrics(1),feedback:[],wn8:historyUnavailable,battlePace:emptyPaceSummary(1)}:{session:session(0,0),metrics:metrics(0),feedback:[],wn8:unavailable,battlePace:emptyPaceSummary(0)});
    render(<App/>);await flush();await openSession();
    expect(screen.getAllByText("N/A").length).toBeGreaterThan(0);
    expect(screen.queryByText("WN8 0")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:/History/}));
    expect(screen.getByLabelText("WN8 N/A, Unavailable")).toBeInTheDocument();
    expect(screen.queryByText("WN8 0")).not.toBeInTheDocument();
  });

  it("returns the workspace to the top after changing the primary section", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    render(<App/>);
    await flush();
    document.documentElement.scrollTop = 480;
    document.body.scrollTop = 480;
    await openSession();
    expect(document.documentElement.scrollTop).toBe(0);
    expect(document.body.scrollTop).toBe(0);
  });

  it("shows a compact current-session empty state in English and Polish without historical battles or metric cards", async () => {
    const unavailable={...sessionWn8(0),state:"unavailable" as const,value:null,eligibleBattles:0,totalBattles:0,coverageRatio:0,unavailableReason:"no_eligible_battles" as const};
    const wn8=wn8Presentation(0);wn8.session=unavailable;
    const historicalViews=battles().map(view=>({...view,battle:{...view.battle,sessionId:"ended-session",tankName:"Historical vehicle"}}));
    mocks.snapshot.mockResolvedValue({...snapshot(0,false,wn8),activeSession:session(0,0),recentBattles:historicalViews});
    mocks.sessionSummary.mockResolvedValue({session:session(0,0),metrics:metrics(0),feedback:[],wn8:unavailable,battlePace:emptyPaceSummary(0)});
    const view=render(<App/>);await flush();await openSession();
    expect(screen.getByText("Current session")).toBeInTheDocument();
    expect(screen.getByText("Waiting for the first battle")).toBeInTheDocument();
    expect(screen.getByText(/0 battles · WN8 N\/A/)).toBeInTheDocument();
    expect(screen.getByText("No battles in the current session.")).toBeInTheDocument();
    expect(document.querySelectorAll(".battle-empty .metric-icon")).toHaveLength(1);
    expect(document.querySelectorAll(".battle-empty .empty-state > strong")).toHaveLength(1);
    expect(document.querySelectorAll(".session-status-row > *")).toHaveLength(3);
    expect(screen.queryByText("Historical Vehicle")).not.toBeInTheDocument();
    expect(screen.queryByText("Recent battles")).not.toBeInTheDocument();
    expect(view.container.querySelector(".session-workspace")).toBeInTheDocument();
    expect(view.container.querySelector(".session-summary-surface")).toBeInTheDocument();
    expect(view.container.querySelector(".session-battle-surface")).toBeInTheDocument();
    expect(view.container.querySelector(".dashboard-metrics")).toBeInTheDocument();
    expect([...view.container.querySelectorAll(".dashboard-metrics .metric strong")].map(node => node.textContent)).toEqual(["—", "—", "—", "—", "—"]);
    cleanup();
    localStorage.setItem("afterbattle-language","pl");
    render(<App/>);await flush();await openSession();
    expect(screen.getByText("Aktualna sesja")).toBeInTheDocument();
    expect(screen.getByText("Oczekiwanie na pierwszą bitwę")).toBeInTheDocument();
    expect(screen.getByText(/0 bitew · WN8 N\/A/)).toBeInTheDocument();
    expect(screen.queryByText(/0 bitwy/)).not.toBeInTheDocument();
    expect(screen.getAllByText("Dane WN8").length).toBeGreaterThan(0);
    expect(screen.getByText("Brak bitew w aktualnej sesji.")).toBeInTheDocument();
  });

  it("localizes inactivity-ended history without exposing the stored enum",async()=>{
    const timedOut={...session(2),id:"timed-session",status:"timed_out" as const,endedAt:1_700_000_300_000};
    const wn8=wn8Presentation(0);wn8.historicalSessions=[{sessionId:timedOut.id,wn8:sessionWn8(2)}];
    mocks.snapshot.mockResolvedValue({...snapshot(0,false,wn8),activeSession:session(0,0),recentSessions:[timedOut]});
    mocks.sessionSummary.mockResolvedValue(sessionReport(session(0,0),[]));
    render(<App/>);await flush();fireEvent.click(screen.getByRole("button",{name:/History/}));
    expect(screen.getByText("Ended after inactivity · 2 battles")).toBeInTheDocument();
    expect(screen.queryByText(/timed_out/)).not.toBeInTheDocument();
  });

  it("shows only battles assigned to the active session and never displays a technical replay name", async () => {
    const value=snapshot(3);const raw="20260711_1116_france-F136_AMX_67_Imbattable_18_cliff.wotreplay";
    value.recentBattles[0].battle={...value.recentBattles[0].battle,tankName:null,vehicleKey:raw,mapName:null,mapKey:"18_cliff"};
    value.recentBattles[2].battle={...value.recentBattles[2].battle,tankName:"Other session vehicle",sessionId:"other-session"};
    mocks.snapshot.mockResolvedValue(value);
    mocks.sessionSummary.mockResolvedValue({session:session(3),metrics:metrics(3),feedback:[],wn8:sessionWn8(3),battlePace:emptyPaceSummary(3)});
    const view=render(<App/>);await flush();await openSession();
    expect(screen.getByText("Battles in the current session")).toBeInTheDocument();
    expect(screen.getByText("AMX 67 Imbattable")).toBeInTheDocument();
    expect(screen.getByText(/Cliff ·/)).toBeInTheDocument();
    expect(screen.queryByText(raw)).not.toBeInTheDocument();
    const rows=[...view.container.querySelectorAll(".battle-row")];
    expect(rows).toHaveLength(29);
    expect(screen.queryByText("Other session vehicle")).not.toBeInTheDocument();
    expect(rows[0]).toHaveTextContent("AMX 67 Imbattable");
    expect(rows[1]).toHaveTextContent("Vehicle");
    expect(rows[0].querySelector(".battle-identity strong")).toHaveAttribute("title","AMX 67 Imbattable");
  });

  it("shows draw and unknown outcomes in the active session and exposes result coverage", async () => {
    const value=snapshot(2);
    value.recentBattles=value.recentBattles.slice(0,2);
    value.recentBattles[0].battle={...value.recentBattles[0].battle,outcome:"draw",dataQuality:"full"};
    value.recentBattles[1].battle={...value.recentBattles[1].battle,outcome:"unknown",dataQuality:"full"};
    const resultMetrics={...metrics(2),winRate:0,outcomeSampleSize:1};
    mocks.snapshot.mockResolvedValue(value);
    mocks.sessionSummary.mockResolvedValue({...sessionReport(session(2),value.recentBattles),metrics:resultMetrics});

    render(<App/>);await flush();await openSession();
    expect(screen.getByText("Draw")).toHaveClass("result-draw");
    expect(screen.getByText("Unknown result")).toHaveClass("result-unknown");
    expect(screen.getAllByText("0% · 1/2").length).toBeGreaterThan(0);
    fireEvent.click(screen.getByText("Draw"));
    expect(screen.getAllByText("Draw").some(node=>node.classList.contains("result-draw"))).toBe(true);
    expect(screen.queryByText(/unknown_result/)).not.toBeInTheDocument();
  });

  it("capitalizes WN8 categories consistently in English and Polish", async () => {
    mocks.snapshot.mockResolvedValue(snapshot(3));
    mocks.sessionSummary.mockResolvedValue(sessionReport(session(3),battles().slice(0,3)));
    render(<App/>);await flush();await openSession();
    expect(screen.getByLabelText("WN8 4,330, Super unicum")).toBeInTheDocument();
    cleanup();localStorage.setItem("afterbattle-language","pl");
    const polish=wn8Presentation(3);polish.battles[0]={...polish.battles[0],value:995};
    mocks.snapshot.mockResolvedValue(snapshot(3,false,polish));
    render(<App/>);await flush();await openSession();
    expect(screen.getByLabelText("WN8 995, Powyżej średniej")).toBeInTheDocument();
  });

  it("clears current-session battles when the active session ends", async () => {
    const ended={...snapshot(0),activeSession:null,recentBattles:battles(),wn8Presentation:{...wn8Presentation(0),session:null}};
    mocks.snapshot.mockResolvedValueOnce(snapshot(3)).mockResolvedValueOnce(ended);
    mocks.sessionSummary.mockResolvedValue(sessionReport(session(3),battles().slice(0,3)));
    render(<App/>);await flush();await openSession();
    expect(document.querySelectorAll(".battle-row")).toHaveLength(30);
    await act(async()=>intervalTick());await flush();
    expect(document.querySelectorAll(".workspace .battle-row")).toHaveLength(0);
    expect(screen.getByText("No battles in the current session.")).toBeInTheDocument();
  });

  it("shows first-run guide once, allows completion without WN8, and keeps only a boolean state",async()=>{
    const unavailable=wn8Presentation(0);unavailable.expectedValues={...unavailable.expectedValues,availability:"unavailable",source:null,sourceVersion:null,sha256:null,vehicleCount:null};
    const first={...snapshot(0,false,unavailable),onboardingComplete:false,recentBattles:[]};
    const completed={...first,onboardingComplete:true};
    mocks.snapshot.mockResolvedValueOnce(first).mockResolvedValue(completed);
    mocks.sessionSummary.mockResolvedValue(sessionReport(session(0,0),[]));
    render(<App/>);await flush();
    expect(screen.getByRole("heading",{name:"Welcome to Afterbattle"})).toBeInTheDocument();
    expect(screen.getAllByText("Unavailable").length).toBeGreaterThan(0);
    fireEvent.click(screen.getByRole("button",{name:"Finish"}));
    await waitFor(()=>expect(mocks.completeOnboarding).toHaveBeenCalledTimes(1));
    await waitFor(()=>expect(screen.queryByRole("heading",{name:"Welcome to Afterbattle"})).not.toBeInTheDocument());
    expect(mocks.completeOnboarding.mock.calls[0]).toEqual([]);
  });

  it("shows configuration action for a missing replay folder and can reopen the guide from About",async()=>{
    const missing={...snapshot(0),configured:false,onboardingComplete:false,sourceStatus:{...snapshot(0).sourceStatus,configured:false,active:false,gameRootDisplay:null}};
    const after={...missing,onboardingComplete:true};
    mocks.snapshot.mockResolvedValueOnce(missing).mockResolvedValue(after);
    render(<App/>);await flush();
    expect(screen.getAllByText("Requires configuration").length).toBeGreaterThan(0);
    expect(screen.getByRole("button",{name:"Continue without configuration"})).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Continue without configuration"}));
    await waitFor(()=>expect(screen.queryByRole("heading",{name:"Welcome to Afterbattle"})).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole("button",{name:/Settings/}));
    expect(screen.getAllByText("Afterbattle").length).toBeGreaterThan(0);
    expect(screen.getByText(/Version 0.1.0-alpha.1/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Open first-run guide"}));
    expect(screen.getByRole("heading",{name:"Welcome to Afterbattle"})).toBeInTheDocument();
  });

  it("shows private alpha About metadata and copies safe diagnostics",async()=>{
    Object.defineProperty(navigator,"clipboard",{configurable:true,value:{writeText:vi.fn().mockResolvedValue(undefined)}});
    mocks.snapshot.mockResolvedValue(snapshot(0));
    render(<App/>);await flush();fireEvent.click(screen.getByRole("button",{name:/Settings/}));
    expect(screen.getByRole("heading",{name:"About"}).closest("section")).toHaveTextContent("Private alpha");
    expect(screen.getByText("Local application with no telemetry or cloud backend.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Copy diagnostics"}));
    await waitFor(()=>expect(mocks.diagnostics).toHaveBeenCalledWith("en"));
    await waitFor(()=>expect(screen.getByText("Diagnostics copied.")).toBeInTheDocument());
  });

  it("shows local vehicle class catalog status and refreshes it without accepting a path",async()=>{
    mocks.snapshot.mockResolvedValue(snapshot(0));
    render(<App/>);await flush();fireEvent.click(screen.getByRole("button",{name:/Settings/}));
    expect(await screen.findByText("Available · 1211 vehicles")).toBeInTheDocument();
    const refresh=screen.getByRole("button",{name:"Refresh vehicle class data"});
    expect(refresh).toBeEnabled();
    fireEvent.click(refresh);
    await waitFor(()=>expect(mocks.refreshVehicleClassCatalog).toHaveBeenCalledWith());
    expect(mocks.refreshVehicleClassCatalog.mock.calls[0]).toEqual([]);
  });

  it("disables vehicle class refresh while updating and shows only a safe failure",async()=>{
    mocks.vehicleClassCatalogStatus.mockResolvedValue({availability:"updating",sourceVersion:null,vehicleCount:0,invalidRecordCount:0,unresolvedCurrentVehicleCount:0,conflictCurrentVehicleCount:0,lastAttemptAt:null,lastSuccessAt:null,lastErrorCode:null,updateInProgress:true,protocolSource:"unconfirmed"});
    mocks.snapshot.mockResolvedValue(snapshot(0));
    render(<App/>);await flush();fireEvent.click(screen.getByRole("button",{name:/Settings/}));
    expect(await screen.findByText("Updating")).toBeInTheDocument();
    expect(screen.getByRole("button",{name:"Refresh vehicle class data"})).toBeDisabled();
    cleanup();
    mocks.vehicleClassCatalogStatus.mockResolvedValue({availability:"unavailable",sourceVersion:null,vehicleCount:0,invalidRecordCount:0,unresolvedCurrentVehicleCount:0,conflictCurrentVehicleCount:0,lastAttemptAt:null,lastSuccessAt:null,lastErrorCode:"no_client",updateInProgress:false,protocolSource:"unconfirmed"});
    mocks.refreshVehicleClassCatalog.mockRejectedValue(new Error("C:\\private\\raw catalog failure"));
    render(<App/>);await flush();fireEvent.click(screen.getByRole("button",{name:/Settings/}));
    fireEvent.click(await screen.findByRole("button",{name:"Refresh vehicle class data"}));
    expect(await screen.findByText("The local catalog could not be refreshed.")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("raw catalog failure");
  });

  it("shows a friendly localized state when the initial IPC snapshot fails",async()=>{
    mocks.snapshot.mockRejectedValue(new Error("C:\\private\\raw-stack"));
    render(<App/>);await flush();
    expect(screen.getByRole("heading",{name:"Afterbattle could not load the interface"})).toBeInTheDocument();
    expect(screen.queryByText(/raw-stack|C:\\private/)).not.toBeInTheDocument();
    expect(screen.getByRole("button",{name:"Restart application"})).toBeInTheDocument();
  });

  it("renders compact unavailable pace context for zero classification coverage",()=>{
    const panel=renderPaceSummary(paceSummary(8,0,0,0,8));
    expect(within(panel).getByText("Kontekst przebiegu niedostępny")).toBeInTheDocument();
    expect(within(panel).getByText("Tych bitew nie można było sklasyfikować na podstawie dostępnych danych.")).toBeInTheDocument();
    expect(within(panel).getByText("Pokrycie klasyfikacji: 0/8")).toBeInTheDocument();
    expect(within(panel).queryByText(/0 z 8 bitew miało/i)).not.toBeInTheDocument();
    for(const label of["Ewidentne","Graniczne","Standardowe","Niedostępne"])expect(within(panel).queryByText(label)).not.toBeInTheDocument();
  });

  it("uses classified battles as the pace denominator for partial coverage",()=>{
    const panel=renderPaceSummary(paceSummary(8,1,2,2,3));
    expect(within(panel).getByText(/3 z 5 sklasyfikowanych bitew miało jednostronny przebieg/)).toBeInTheDocument();
    expect(within(panel).getByText("Klasyfikacja była dostępna dla 5 z 8 bitew.")).toBeInTheDocument();
    expect(within(panel).queryByText(/3 z 8 bitew miało/i)).not.toBeInTheDocument();
  });

  it("does not infer no one-sided battles from partial pace coverage",()=>{
    const panel=renderPaceSummary(paceSummary(8,0,0,5,3));
    expect(within(panel).getByText("Żadna z 5 sklasyfikowanych bitew nie spełniła kryteriów jednostronnego przebiegu v1.")).toBeInTheDocument();
    expect(within(panel).getByText("Klasyfikacja była dostępna dla 5 z 8 bitew.")).toBeInTheDocument();
    expect(within(panel).queryByText(/Żadna z 8 bitew/)).not.toBeInTheDocument();
  });

  it("uses all battles as the pace denominator only with full coverage",()=>{
    const panel=renderPaceSummary(paceSummary(8,1,1,6,0));
    expect(within(panel).getByText(/2 z 8 bitew miało jednostronny przebieg/)).toBeInTheDocument();
    expect(within(panel).queryByText(/sklasyfikowanych bitew miało/)).not.toBeInTheDocument();
  });

  it("states no one-sided pace only when full coverage supports it",()=>{
    const panel=renderPaceSummary(paceSummary(8,0,0,8,0));
    expect(within(panel).getByText("Żadna z 8 bitew nie spełniła kryteriów jednostronnego przebiegu v1.")).toBeInTheDocument();
  });

  it("renders pace empty state without presenting zero over zero as analysis",()=>{
    const panel=renderPaceSummary(paceSummary(0,0,0,0,0));
    expect(within(panel).getByText("Kontekst pojawi się po wykryciu pierwszej pełnej bitwy.")).toBeInTheDocument();
    expect(panel).not.toHaveTextContent("0/0");
    expect(within(panel).queryByText("Ewidentne")).not.toBeInTheDocument();
  });

  it("provides equivalent English zero and partial pace coverage states",()=>{
    let panel=renderPaceSummary(paceSummary(8,0,0,0,8),"en");
    expect(within(panel).getByText("Pace context unavailable")).toBeInTheDocument();
    expect(within(panel).getByText("These battles could not be classified from the available data.")).toBeInTheDocument();
    expect(within(panel).getByText("Classification coverage: 0/8")).toBeInTheDocument();
    cleanup();
    panel=renderPaceSummary(paceSummary(8,1,2,2,3),"en");
    expect(within(panel).getByText(/3 of 5 classified battles had a one-sided pace/)).toBeInTheDocument();
    expect(within(panel).getByText("Classification was available for 5 of 8 battles.")).toBeInTheDocument();
  });

  it("keeps pace counters invariant and copy non-causal",()=>{
    const value=paceSummary(8,1,2,2,3);
    const panel=renderPaceSummary(value,"en");
    expect(value.classifiedBattles+value.unknownBattles).toBe(value.totalBattles);
    expect(within(panel).getByText("Obvious").nextElementSibling).toHaveTextContent("1");
    expect(within(panel).getByText("Possible").nextElementSibling).toHaveTextContent("2");
    expect(within(panel).getByText("Standard").nextElementSibling).toHaveTextContent("2");
    expect(within(panel).getByText("Unavailable").nextElementSibling).toHaveTextContent("3");
    expect(panel.textContent).not.toMatch(/\bbecause\b|\bdue to\b|\bcaused\b/i);
  });
});
