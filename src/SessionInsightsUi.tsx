import { translate, type TranslationKey } from "./i18n";
import { battleCountLabel, vehicleDisplayName } from "./presentation";
import type { Language, SessionInsight, SessionInsightEvidenceTextKey, SessionInsightPresentation, SessionInsightSummary } from "./types";
import { MetricIcon, ProgressBar } from "./Ui";

const evidenceKeys: Record<SessionInsightEvidenceTextKey, TranslationKey> = {
  wn8_above_norm: "insightWn8Above",
  wn8_below_norm: "insightWn8Below",
  damage_above_norm: "insightDamageAbove",
  damage_below_norm: "insightDamageBelow",
  survival_above_norm: "insightSurvivalAbove",
  survival_below_norm: "insightSurvivalBelow",
  assist_above_norm: "insightAssistAbove",
  assist_below_norm: "insightAssistBelow",
};

const confidenceKeys: Record<SessionInsightSummary["confidence"], TranslationKey> = {
  insufficient: "baselineInsufficient",
  preliminary: "baselinePreliminary",
  useful: "baselineUseful",
  reliable: "baselineReliable",
  stable: "baselineStable",
};

function locale(language: Language) {
  return language === "pl" ? "pl-PL" : "en-GB";
}

function insightText(insight: SessionInsight, language: Language) {
  const delta = new Intl.NumberFormat(locale(language), { maximumFractionDigits: 1 }).format(Math.abs(insight.deltaValue));
  return translate(language, evidenceKeys[insight.evidenceTextKey], { delta });
}

function vehicleName(summary: SessionInsightSummary, language: Language) {
  return vehicleDisplayName(summary, language);
}

function confidenceLine(summary: SessionInsightSummary, language: Language) {
  return `${translate(language, confidenceKeys[summary.confidence])} · ${battleCountLabel(summary.baselineEligibleBattles, language)}`;
}

function AvailableSummary({ summary, language }: { summary: SessionInsightSummary; language: Language }) {
  const empty = summary.strongestPositive === null && summary.strongestNegative === null;
  return <>
    {empty ? <p className="insight-close-to-norm">{translate(language, "sessionCloseToNorm")}</p> : <div className="insight-cards">
      {summary.strongestPositive && <article className="insight-card insight-positive"><small>{translate(language, "strongestPositiveSignal")}</small><strong>{insightText(summary.strongestPositive, language)}</strong></article>}
      {summary.strongestNegative && <article className="insight-card insight-negative"><small>{translate(language, "largestDeviation")}</small><strong>{insightText(summary.strongestNegative, language)}</strong></article>}
    </div>}
    <small className="insight-confidence">{confidenceLine(summary, language)}</small>
  </>;
}

function PreliminarySummary({ summary, language }: { summary: SessionInsightSummary; language: Language }) {
  const remaining = Math.max(0, 30 - summary.baselineEligibleBattles);
  if (summary.baselineEligibleBattles < 10) return <div className="insight-progress-state">
    <strong>{translate(language, "tooFewEarlierBattlesInsight")}</strong>
    <small className="insight-progress">{translate(language, "usefulBaselineProgress", { count: remaining })}</small>
  </div>;
  return <>
    <p className="insight-preliminary">{translate(language, "preliminarySignalNotice")}</p>
    {summary.supportingSignals.length > 0 && <ul className="preliminary-signals">{summary.supportingSignals.map(signal => <li key={signal.metric}>{insightText(signal, language)}</li>)}</ul>}
    <small className="insight-progress">{translate(language, "usefulBaselineProgress", { count: remaining })}</small>
  </>;
}

function InsightSummaryView({ summary, language, showVehicle }: { summary: SessionInsightSummary; language: Language; showVehicle: boolean }) {
  return <article className={`insight-summary insight-${summary.state}`}>
    {showVehicle && <h4>{vehicleName(summary, language)}</h4>}
    {summary.state === "available" && <AvailableSummary summary={summary} language={language}/>}
    {summary.state === "insufficient_baseline" && <PreliminarySummary summary={summary} language={language}/>}
    {summary.state === "insufficient_session" && <div className="insight-progress-state"><strong>{translate(language, "tooFewSessionBattles")}</strong><p>{translate(language, "sessionInsightMinimum", { count: summary.sessionEligibleBattles })}</p></div>}
    {summary.state === "unavailable" && <p>{translate(language, "noComparableInsightData")}</p>}
  </article>;
}

function InsufficientDataList({ summaries, language }: { summaries: SessionInsightSummary[]; language: Language }) {
  return <section className="insight-insufficient-group"><div className="insight-insufficient-heading"><MetricIcon name="performance"/><div><h4>{translate(language, "insightDataNeedsCompletion")}</h4><p>{translate(language, "tooFewEarlierBattlesInsight")}</p></div></div><div className="insight-insufficient-list">{summaries.map(summary => {
    const remaining = Math.max(0, 30 - summary.baselineEligibleBattles);
    const name = vehicleName(summary, language);
    return <div className="insight-insufficient-row" key={summary.vehicleId ?? name}><div><strong>{name}</strong><small>{translate(language, "usefulBaselineProgress", { count: remaining })}</small></div><ProgressBar value={Math.min(30, summary.baselineEligibleBattles)} max={30} label={name}/></div>;
  })}</div></section>;
}

export function SessionInsightsPanel({ insights, language }: { insights: SessionInsightPresentation; language: Language }) {
  const mixed = insights.summaries.length > 1;
  const insufficient = insights.summaries.filter(summary => summary.state === "insufficient_baseline");
  const groupedInsufficient = insufficient.length > 1;
  const individual = groupedInsufficient ? insights.summaries.filter(summary => summary.state !== "insufficient_baseline") : insights.summaries;
  return <section className="session-insights" aria-label={translate(language, "keySignals")}>
    <div className="section-heading"><h3>{translate(language, "keySignals")}</h3></div>
    {insights.summaries.length > 0 ? <div className={`insight-summary-list ${mixed ? "mixed" : ""}`}>{individual.map(summary => <InsightSummaryView key={summary.vehicleId ?? "session"} summary={summary} language={language} showVehicle={mixed}/>) }{groupedInsufficient && <InsufficientDataList summaries={insufficient} language={language}/>}</div> : <p>{translate(language, "noComparableInsightData")}</p>}
  </section>;
}
