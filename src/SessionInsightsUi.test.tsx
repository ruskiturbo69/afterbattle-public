import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { SessionInsightsPanel } from "./SessionInsightsUi";
import type { SessionInsight, SessionInsightPresentation, SessionInsightSummary } from "./types";

const signal = (
  metric: SessionInsight["metric"],
  direction: SessionInsight["direction"],
  deltaValue: number,
): SessionInsight => ({
  metric,
  direction,
  currentValue: metric === "survival" ? 38 : 2_260,
  baselineValue: metric === "survival" ? 50 : 2_000,
  deltaValue,
  deltaUnit: metric === "survival" ? "percentage_points" : "percent",
  normalizedStrength: Math.min(3, Math.abs(deltaValue) / 10),
  evidenceTextKey: `${metric}_${direction === "positive" ? "above" : "below"}_norm` as SessionInsight["evidenceTextKey"],
});

const summary = (overrides: Partial<SessionInsightSummary> = {}): SessionInsightSummary => ({
  version: "session-deviation-v1",
  state: "available",
  confidence: "useful",
  vehicleId: 1,
  vehicleKey: "vehicle-1",
  tankName: "Tank One",
  baselineEligibleBattles: 34,
  sessionEligibleBattles: 4,
  strongestPositive: null,
  strongestNegative: null,
  supportingSignals: [],
  unavailableReason: null,
  ...overrides,
});

const presentation = (...summaries: SessionInsightSummary[]): SessionInsightPresentation => ({
  version: "session-deviation-v1",
  state: summaries.some(item => item.state === "available") ? "available" : summaries[0]?.state ?? "unavailable",
  summaries,
  unavailableReason: summaries[0]?.unavailableReason ?? null,
});

afterEach(cleanup);

describe("deterministic session insight presentation", () => {
  it("shows the Key signals section in a session report", () => {
    render(<SessionInsightsPanel insights={presentation(summary())} language="en"/>);
    expect(screen.getByRole("region", { name: "Key signals" })).toBeInTheDocument();
  });

  it("describes positive damage as an observation without advice", () => {
    const damage = signal("damage", "positive", 13);
    const view = render(<SessionInsightsPanel insights={presentation(summary({ strongestPositive: damage, supportingSignals: [damage] }))} language="en"/>);
    expect(screen.getByText("Average damage was 13% higher than your norm.")).toBeInTheDocument();
    expect(view.container.textContent?.toLowerCase()).not.toMatch(/should|advice|problem|recommend/);
  });

  it("describes negative survival in percentage points", () => {
    const survival = signal("survival", "negative", -12);
    render(<SessionInsightsPanel insights={presentation(summary({ strongestNegative: survival, supportingSignals: [survival] }))} language="en"/>);
    expect(screen.getByText("Survival was 12 percentage points lower than your norm.")).toBeInTheDocument();
  });

  it("shows a close-to-norm message and no empty signal cards", () => {
    const view = render(<SessionInsightsPanel insights={presentation(summary())} language="en"/>);
    expect(screen.getByText("The session was close to your norm.")).toBeInTheDocument();
    expect(screen.queryByText("Strongest positive signal")).not.toBeInTheDocument();
    expect(screen.queryByText("Largest deviation")).not.toBeInTheDocument();
    expect(view.container.querySelectorAll(".insight-card")).toHaveLength(0);
  });

  it("shows preliminary signals without strong positive or negative cards", () => {
    const damage = signal("damage", "positive", 13);
    const view = render(<SessionInsightsPanel insights={presentation(summary({ state: "insufficient_baseline", confidence: "preliminary", baselineEligibleBattles: 18, strongestPositive: null, supportingSignals: [damage], unavailableReason: "baseline_too_small" }))} language="en"/>);
    expect(screen.getByText("Preliminary signal — the sample may still change noticeably.")).toBeInTheDocument();
    expect(screen.getByText("Average damage was 13% higher than your norm.")).toBeInTheDocument();
    expect(view.container.querySelectorAll(".insight-card")).toHaveLength(0);
  });

  it("shows only progress for an insufficient baseline", () => {
    render(<SessionInsightsPanel insights={presentation(summary({ state: "insufficient_baseline", confidence: "insufficient", baselineEligibleBattles: 5, sessionEligibleBattles: 3, unavailableReason: "baseline_too_small" }))} language="en"/>);
    expect(screen.getByText("Too few earlier battles for a stable summary.")).toBeInTheDocument();
    expect(screen.getByText("25 more earlier battles are needed for a useful norm.")).toBeInTheDocument();
    expect(screen.queryByText(/Preliminary signal/)).not.toBeInTheDocument();
  });

  it("shows session sample progress for one or two eligible battles", () => {
    render(<SessionInsightsPanel insights={presentation(summary({ state: "insufficient_session", sessionEligibleBattles: 2, unavailableReason: "session_too_small" }))} language="en"/>);
    expect(screen.getByText("Too few battles in this session")).toBeInTheDocument();
    expect(screen.getByText("Play at least 3 qualifying battles in this session to receive a summary. Current: 2.")).toBeInTheDocument();
  });

  it("keeps mixed-session vehicle observations separate", () => {
    const damage = signal("damage", "positive", 13);
    const survival = signal("survival", "negative", -12);
    render(<SessionInsightsPanel insights={presentation(
      summary({ vehicleId: 1, tankName: "Tank One", strongestPositive: damage, supportingSignals: [damage] }),
      summary({ vehicleId: 2, vehicleKey: "vehicle-2", tankName: "Tank Two", strongestNegative: survival, supportingSignals: [survival] }),
    )} language="en"/>);
    expect(screen.getByRole("heading", { name: "Tank One" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Tank Two" })).toBeInTheDocument();
    expect(screen.getAllByRole("article")).toHaveLength(4);
  });

  it("uses the shared display name and never renders raw vehicle keys", () => {
    const raw = "uk-GB147_FV4025_Contriver";
    render(<SessionInsightsPanel insights={presentation(
      summary({ vehicleId: 1, tankName: null, vehicleKey: raw }),
      summary({ vehicleId: 2, tankName: null, vehicleKey: "usa-A179_Black_Rock" }),
    )} language="en"/>);
    expect(screen.getByRole("heading", { name: "FV4025 Contriver" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Black Rock" })).toBeInTheDocument();
    expect(document.body.textContent).not.toContain(raw);
    expect(document.body.textContent).not.toContain("usa-A179");
  });

  it("groups multiple insufficient vehicle baselines into one compact progress section", () => {
    render(<SessionInsightsPanel insights={presentation(
      summary({ vehicleId: 1, state: "insufficient_baseline", tankName: null, vehicleKey: "uk-GB147_FV4025_Contriver", baselineEligibleBattles: 1, unavailableReason: "baseline_too_small" }),
      summary({ vehicleId: 2, state: "insufficient_baseline", tankName: null, vehicleKey: "germany-G177_E65_Zwilling", baselineEligibleBattles: 0, unavailableReason: "baseline_too_small" }),
      summary({ vehicleId: 3, state: "insufficient_baseline", tankName: null, vehicleKey: "france-F136_AMX_67_Imbattable", baselineEligibleBattles: 2, unavailableReason: "baseline_too_small" }),
    )} language="en"/>);
    expect(screen.getByRole("heading", { name: "Data needs completing" })).toBeInTheDocument();
    expect(document.querySelectorAll(".insight-insufficient-row strong")).toHaveLength(3);
    expect(screen.getAllByText("FV4025 Contriver").length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText("E65 Zwilling").length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText("AMX 67 Imbattable").length).toBeGreaterThanOrEqual(1);
    expect(document.querySelectorAll(".insight-insufficient-group")).toHaveLength(1);
    expect(document.querySelectorAll(".insight-summary")).toHaveLength(0);
  });

  it("keeps exact baseline progress at 0, 1 and 29 without a fake visual minimum", () => {
    render(<SessionInsightsPanel insights={presentation(
      summary({ vehicleId: 1, state: "insufficient_baseline", tankName: "Zero", baselineEligibleBattles: 0, unavailableReason: "baseline_too_small" }),
      summary({ vehicleId: 2, state: "insufficient_baseline", tankName: "One", baselineEligibleBattles: 1, unavailableReason: "baseline_too_small" }),
      summary({ vehicleId: 3, state: "insufficient_baseline", tankName: "Twenty Nine", baselineEligibleBattles: 29, unavailableReason: "baseline_too_small" }),
    )} language="en"/>);
    expect(screen.getByRole("progressbar", { name: "Zero" }).firstElementChild).toHaveStyle({ width: "0%" });
    expect(screen.getByRole("progressbar", { name: "One" }).firstElementChild).toHaveStyle({ width: `${100 / 30}%` });
    expect(screen.getByRole("progressbar", { name: "Twenty Nine" }).firstElementChild).toHaveStyle({ width: `${29 / 30 * 100}%` });
  });

  it("never renders causal or prescriptive wording", () => {
    const damage = signal("damage", "negative", -15);
    const view = render(<SessionInsightsPanel insights={presentation(summary({ strongestNegative: damage, supportingSignals: [damage] }))} language="pl"/>);
    expect(view.container.textContent?.toLowerCase()).not.toMatch(/powinieneś|błąd|zła pozycja|problem|zalecenie|challenge/);
  });

  it("supports Polish and English copy", () => {
    const damage = signal("damage", "positive", 13);
    const insights = presentation(summary({ strongestPositive: damage, supportingSignals: [damage] }));
    const view = render(<SessionInsightsPanel insights={insights} language="pl"/>);
    expect(screen.getByRole("region", { name: "Najważniejsze sygnały" })).toBeInTheDocument();
    expect(screen.getByText("Średnie obrażenia były o 13% wyższe od Twojej normy.")).toBeInTheDocument();
    view.rerender(<SessionInsightsPanel insights={insights} language="en"/>);
    expect(screen.getByRole("region", { name: "Key signals" })).toBeInTheDocument();
    expect(screen.getByText("Average damage was 13% higher than your norm.")).toBeInTheDocument();
  });
});
