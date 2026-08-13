import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ChallengeHistory, ChallengePanel, ChallengeSuggestionsPanel } from "./ChallengeUi";
import type { ChallengePresentation, ChallengeSuggestion } from "./types";

const mocks = vi.hoisted(() => ({
  challengeSuggestions: vi.fn(),
  startVehicleChallenge: vi.fn(),
  abandonActiveChallenge: vi.fn(),
  challengeHistory: vi.fn(),
}));
vi.mock("./api", () => ({
  AppCommandError: class AppCommandError extends Error {
    constructor(public code = "stale_suggestion") { super(code); }
  },
  api: mocks,
}));

const suggestion = (overrides: Partial<ChallengeSuggestion> = {}): ChallengeSuggestion => ({
  suggestionId: "a".repeat(64), challengeType: "damage_consistency", vehicleId: 42,
  vehicleName: "Synthetic tank", vehicleClass: "heavy_tank", targetBattles: 5,
  requiredSuccesses: 4, frozenBaselineValue: 2_000, thresholdValue: 1_400,
  contributionMetricKind: "damage", contributionFloor: null, evidenceMetric: "damage",
  evidenceDelta: -20, evidenceNormalizedStrength: 2, baselineConfidence: "useful",
  baselineEligibleBattles: 40, baselineMetricEligibleBattles: 40,
  baselineVersion: "personal-baseline-v1", baselineCutoff: 1_700_000_000_000,
  baselineWindow: "last100", insightVersion: "session-deviation-v1",
  challengeEngineVersion: "vehicle-challenge-v1", suggestionVersion: "vehicle-challenge-suggestion-v1",
  formulaVersion: "wn8-standard-v1", expectedSnapshotVersion: "synthetic-v1",
  expectedSnapshotSha256: "f".repeat(64), vehicleClassSource: "wg_client_packed_catalog",
  vehicleClassResolutionState: "resolved", vehicleClassResolverVersion: "vehicle-class-resolver-v1",
  vehicleClassCatalogSchemaVersion: 1,
  compactDescriptorProtocolSource: "externally_documented_and_runtime_validated",
  frozenDamageBaseline: 2_000, frozenSurvivalBaseline: 40,
  frozenCombinedContributionBaseline: null, frozenSpottingAssistBaseline: 300,
  frozenTrackingAssistBaseline: 100, frozenStunAssistBaseline: null,
  ...overrides,
});

const challenge = (overrides: Partial<ChallengePresentation> = {}): ChallengePresentation => ({
  id: "safe-challenge-id", schemaVersion: 1, engineVersion: "vehicle-challenge-v1",
  suggestionVersion: "vehicle-challenge-suggestion-v1", status: "active",
  challengeType: "effective_survival", vehicleId: 42, vehicleName: "Synthetic tank",
  vehicleClass: "heavy_tank", vehicleClassSource: "wg_client_packed_catalog",
  vehicleClassResolutionState: "resolved", vehicleClassResolverVersion: "vehicle-class-resolver-v1",
  vehicleClassCatalogSchemaVersion: 1,
  compactDescriptorProtocolSource: "externally_documented_and_runtime_validated",
  createdAt: 1_700_000_000_000, startedAt: 1_700_000_000_000,
  eligibleAfter: 1_700_000_001_000, finishedAt: null, targetBattles: 5,
  requiredSuccesses: 3, frozenBaselineValue: 40, thresholdValue: null,
  contributionMetricKind: "damage", contributionFloor: 1_000,
  baselineVersion: "personal-baseline-v1", baselineCutoff: 1_699_000_000_000,
  baselineWindow: "last100", baselineConfidence: "useful", baselineEligibleBattles: 40,
  completedBattles: 2, successfulBattles: 1,
  battles: [{ ordinal: 1, battleTime: 1_700_000_010_000, metricValue: 1, contributionValue: 1_200, survived: true, success: true }],
  ...overrides,
});

describe("vehicle challenges UI", () => {
  beforeEach(() => {
    mocks.challengeSuggestions.mockReset();
    mocks.startVehicleChallenge.mockReset();
    mocks.abandonActiveChallenge.mockReset();
    mocks.challengeHistory.mockReset();
    mocks.startVehicleChallenge.mockResolvedValue(challenge());
    mocks.abandonActiveChallenge.mockResolvedValue(challenge({ status: "abandoned" }));
    mocks.challengeHistory.mockResolvedValue({ items: [], nextOffset: null });
  });
  afterEach(() => { cleanup(); vi.restoreAllMocks(); });

  it("renders at most two class-valid suggestions and starts with only sessionId and suggestionId", async () => {
    mocks.challengeSuggestions.mockResolvedValue({
      suggestions: [
        suggestion(),
        suggestion({ suggestionId: "b".repeat(64), challengeType: "effective_survival", thresholdValue: null, contributionFloor: 1_000 }),
        suggestion({ suggestionId: "c".repeat(64) }),
      ],
      unavailableReason: null,
    });
    const changed = vi.fn();
    render(<ChallengeSuggestionsPanel sessionId="session-safe" active={false} language="en" onChanged={changed}/>);
    expect((await screen.findAllByRole("button", { name: "Choose this goal" }))).toHaveLength(2);
    fireEvent.click(screen.getAllByRole("button", { name: "Choose this goal" })[0]);
    await waitFor(() => expect(mocks.startVehicleChallenge).toHaveBeenCalledWith("session-safe", "a".repeat(64)));
    expect(mocks.startVehicleChallenge.mock.calls[0]).toHaveLength(2);
    expect(changed).toHaveBeenCalled();
    expect(document.body.textContent).not.toContain("f".repeat(64));
  });

  it("uses the same friendly vehicle name for suggestions, active goals and history", async () => {
    const raw = "france-F136_AMX_67_Imbattable";
    mocks.challengeSuggestions.mockResolvedValue({ suggestions: [suggestion({ vehicleName: raw })], unavailableReason: null });
    mocks.challengeHistory.mockResolvedValue({ items: [challenge({ vehicleName: raw, status: "completed", finishedAt: 1_700_000_020_000 })], nextOffset: null });
    const view = render(<><ChallengeSuggestionsPanel sessionId="session" active={false} language="en" onChanged={vi.fn()}/><ChallengePanel challenge={challenge({ vehicleName: raw })} language="en"/><ChallengeHistory language="en"/></>);
    await waitFor(() => expect(screen.getAllByText("AMX 67 Imbattable").length).toBeGreaterThanOrEqual(3));
    expect(view.container.textContent).not.toContain(raw);
  });

  it("fails closed for class-inconsistent and malformed fixtures and presents Polish neutral copy", async () => {
    mocks.challengeSuggestions.mockResolvedValue({
      suggestions: [
        suggestion({ challengeType: "spotting_assist_consistency" }),
        suggestion({ suggestionId: "b".repeat(64), thresholdValue: null }),
      ],
      unavailableReason: "vehicle_class_unavailable",
    });
    render(<ChallengeSuggestionsPanel sessionId="session" active={false} language="pl" onChanged={vi.fn()}/>);
    await waitFor(() => expect(mocks.challengeSuggestions).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: "Wybieram ten cel" })).not.toBeInTheDocument();
    expect(screen.getByText("Klasa pojazdu nie jest obecnie dostępna.")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("spotting_assist_consistency");
  });

  it("shows active progress and requires confirmation before abandoning", async () => {
    const confirm = vi.spyOn(window, "confirm").mockReturnValueOnce(false).mockReturnValueOnce(true);
    const changed = vi.fn();
    render(<ChallengePanel challenge={challenge()} language="en" active onChanged={changed}/>);
    expect(screen.getByText("2/5")).toBeInTheDocument();
    expect(screen.getByText("Successful battles: 1/3")).toBeInTheDocument();
    expect(screen.getByText("A battle succeeds only when you survive and reach the minimum required contribution.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Abandon goal" }));
    expect(mocks.abandonActiveChallenge).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Abandon goal" }));
    await waitFor(() => expect(mocks.abandonActiveChallenge).toHaveBeenCalledTimes(1));
    expect(confirm).toHaveBeenCalledTimes(2);
    expect(changed).toHaveBeenCalled();
  });

  it("explains a stale suggestion and refreshes it without trusting the old DTO", async () => {
    const { AppCommandError } = await import("./api");
    mocks.challengeSuggestions
      .mockResolvedValueOnce({ suggestions: [suggestion()], unavailableReason: null })
      .mockResolvedValueOnce({ suggestions: [], unavailableReason: "no_supported_negative_signal" })
      .mockResolvedValueOnce({ suggestions: [], unavailableReason: "no_supported_negative_signal" });
    mocks.startVehicleChallenge.mockRejectedValueOnce(new AppCommandError("stale_suggestion"));
    render(<ChallengeSuggestionsPanel sessionId="session-safe" active={false} language="en" onChanged={vi.fn()}/>);
    fireEvent.click(await screen.findByRole("button", { name: "Choose this goal" }));
    expect(await screen.findByText("This suggestion is no longer current.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Refresh suggestions" }));
    await waitFor(() => expect(mocks.challengeSuggestions).toHaveBeenCalledTimes(3));
    expect(screen.queryByRole("button", { name: "Choose this goal" })).not.toBeInTheDocument();
  });

  it("loads paginated history and explains counted battles without raw enums or hashes", async () => {
    mocks.challengeHistory
      .mockResolvedValueOnce({ items: [challenge({ status: "completed", finishedAt: 1_700_000_020_000, completedBattles: 5, successfulBattles: 4 })], nextOffset: 20 })
      .mockResolvedValueOnce({ items: [challenge({ id: "second", status: "abandoned", finishedAt: 1_700_000_030_000 })], nextOffset: null });
    render(<ChallengeHistory language="en"/>);
    const summary = await screen.findByText("Goal completed");
    expect(screen.getByText(/Useful sample · Last 100 battles/)).toBeInTheDocument();
    fireEvent.click(summary.closest("summary")!);
    expect(screen.getByText("Counted battle results")).toBeInTheDocument();
    expect(screen.getByText("Success")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Load more" }));
    await waitFor(() => expect(mocks.challengeHistory).toHaveBeenLastCalledWith(20, 20));
    expect(await screen.findByText("Goal abandoned")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("effective_survival");
    expect(document.body.textContent).not.toContain("expectedSnapshot");
  });
});
