import { useEffect, useMemo, useState } from "react";
import { api } from "./api";
import { ChallengePanel } from "./ChallengeUi";
import { translate, type TranslationKey } from "./i18n";
import { metricKeys, rangeKeys, usePerformanceTrends } from "./PerformanceTrends";
import { battleCountLabel, battleOutcomePresentation, historyBattleIdentity, wn8Category, type Wn8Category } from "./presentation";
import { TrendChart } from "./TrendChart";
import type { AppSnapshot, BattleHistoryItem, Language, PerformanceMetricTrend, PerformanceTrendMetric, PerformanceTrendSignal, SessionSummary } from "./types";
import { EmptyState, MetricCard, MetricIcon, PageHeader, ProgressBar, SegmentedControl, StatusChip, SurfaceCard, TrendDelta, type IconName } from "./Ui";

const locale = (language: Language) => language === "pl" ? "pl-PL" : "en-GB";
const formatNumber = (value: number | null, language: Language, suffix = "") => value === null ? "—" : `${new Intl.NumberFormat(locale(language), { maximumFractionDigits: 0 }).format(value)}${suffix}`;
const formatDate = (value: number, language: Language) => new Intl.DateTimeFormat(locale(language), { dateStyle: "medium", timeStyle: "short" }).format(value);
const categoryKeys: Record<Wn8Category, TranslationKey> = { very_bad: "wn8VeryBad", bad: "wn8Bad", below_average: "wn8BelowAverage", average: "wn8Average", above_average: "wn8AboveAverage", good: "wn8Good", very_good: "wn8VeryGood", great: "wn8Great", unicum: "wn8Unicum", super_unicum: "wn8SuperUnicum" };
const metrics: PerformanceTrendMetric[] = ["wn8", "damage", "survival", "win_rate"];
const ranges = ["last10", "last30", "last100"] as const;
const metricIcons: Record<PerformanceTrendMetric, IconName> = { wn8: "performance", damage: "damage", survival: "survival", win_rate: "win-rate" };

function SignalCard({ signal, language, kind, enoughData }: { signal: PerformanceTrendSignal | null; language: Language; kind: "positive" | "negative"; enoughData: boolean }) {
  const icon = signal ? metricIcons[signal.metric] : "performance";
  const unit = signal?.metric === "survival" ? "pp" : "%";
  const neutral = enoughData ? "stableForm" : "insufficientTrendData";
  return <SurfaceCard variant="raised" className={`trend-signal-card ${signal ? kind : "neutral"}`}>
    <MetricIcon name={icon} tone={signal ? (kind === "positive" ? "positive" : "negative") : "neutral"}/>
    <span className="eyebrow">{translate(language, kind === "positive" ? "bestTrend" : "weakestTrend")}</span>
    <h3>{signal ? translate(language, metricKeys[signal.metric]) : translate(language, neutral)}</h3>
    {signal ? <><TrendDelta direction={signal.direction} value={signal.delta} language={language} unit={unit}/><p>{translate(language, "currentValue")}: <strong>{formatNumber(signal.currentValue, language, signal.metric === "survival" ? "%" : "")}</strong> · {translate(language, "previousValue")}: {formatNumber(signal.previousValue, language, signal.metric === "survival" ? "%" : "")}</p></> : <p>{translate(language, enoughData ? "stableFormDescription" : "notEnoughTrendComparison")}</p>}
  </SurfaceCard>;
}

function RecentBattle({ item, language }: { item: BattleHistoryItem; language: Language }) {
  const identity = historyBattleIdentity(item, language);
  const result = battleOutcomePresentation(item.outcome, language);
  return <article className="home-battle-row"><MetricIcon name="vehicle"/><div><strong>{identity.vehicle}</strong><small>{formatDate(item.battleTime, language)}</small></div><span className={result.className}>{result.label}</span><span><small>WN8</small><b>{formatNumber(item.wn8.state === "available" ? item.wn8.value : null, language)}</b></span><span><small>{translate(language, "damageShort")}</small><b>{formatNumber(item.damage, language)}</b></span><span><small>XP</small><b>{formatNumber(item.xp, language)}</b></span></article>;
}

function ReadinessCard({ report, language }: { report: NonNullable<ReturnType<typeof usePerformanceTrends>["report"]>; language: Language }) {
  const ready = Math.min(10, report.currentBattleCount) + Math.min(10, report.previousBattleCount);
  return <SurfaceCard variant="raised" className="summary-instrument readiness-card"><MetricIcon name="tracker" tone="action"/><span className="eyebrow">{translate(language, "comparisonReadiness")}</span><h3>{ready}/20</h3><ProgressBar value={ready} max={20} label={translate(language, "comparisonReadiness")}/><p>{translate(language, "comparisonWindows", { current: Math.min(10, report.currentBattleCount), previous: Math.min(10, report.previousBattleCount) })}</p></SurfaceCard>;
}

function CoverageCard({ trend, report, language }: { trend: PerformanceMetricTrend | null; report: NonNullable<ReturnType<typeof usePerformanceTrends>["report"]>; language: Language }) {
  return <SurfaceCard variant="raised" className="summary-instrument coverage-card"><MetricIcon name="performance" tone="performance"/><span className="eyebrow">{translate(language, "dataCoverage")}</span><h3>{trend ? `${trend.currentSampleSize}/${report.currentBattleCount}` : `0/${report.currentBattleCount}`}</h3><p>{trend ? `${Math.round(trend.currentCoverage * 100)}% · ${translate(language, "currentPeriod")}` : translate(language, "noTrendData")}</p></SurfaceCard>;
}

export function HomeOverview({ snapshot, language, busy, onSession, onStart, onImport, onGoal, onOpenSession }: { snapshot: AppSnapshot; language: Language; busy: boolean; onSession: () => void; onStart: () => void; onImport: () => void; onGoal: () => void; onOpenSession: (summary: SessionSummary) => void }) {
  const [metric, setMetric] = useState<PerformanceTrendMetric>("wn8");
  const { range, setRange, report, loading, error } = usePerformanceTrends(null);
  const [recent, setRecent] = useState<BattleHistoryItem[]>([]);
  const [lastSummary, setLastSummary] = useState<SessionSummary | null>(null);
  const lastSession = useMemo(() => snapshot.recentSessions.find(session => session.status !== "active") ?? null, [snapshot.recentSessions]);
  useEffect(() => {
    let current = true;
    const history = api.battleHistory({ vehicleId: null, dataQuality: "all", wn8Availability: "all", dateFrom: null, dateTo: null, cursor: null, pageSize: 5 })
      .then(page => { if (current) setRecent(page.items.slice(0, 5)); })
      .catch(() => { if (current) setRecent([]); });
    const summary = lastSession ? api.sessionSummary(lastSession.id).then(value => { if (current) setLastSummary(value); }).catch(() => { if (current) setLastSummary(null); }) : Promise.resolve().then(() => setLastSummary(null));
    void Promise.allSettled([history, summary]);
    return () => { current = false; };
  }, [lastSession?.id, snapshot.sourceStatus.lastReplayAt]);
  const trend: PerformanceMetricTrend | null = report?.metrics.find(item => item.metric === metric) ?? null;
  const wn8 = report?.metrics.find(item => item.metric === "wn8") ?? null;
  const category = wn8Category(wn8?.currentValue ?? null);
  const enoughTrendData = Boolean(report && report.currentBattleCount >= 10 && report.previousBattleCount >= 10);
  const hasObservedHistory = Boolean((snapshot.activeSession?.battleCount ?? 0) > 0 || (report?.currentBattleCount ?? 0) > 0 || recent.length || lastSummary || snapshot.recentSessions.some(session => session.status !== "active"));
  return <div className="home-overview"><PageHeader eyebrow={translate(language, snapshot.sourceStatus.paused ? "trackerPaused" : "trackerRunning")} title={translate(language, "welcomeBack")} description={translate(language, "homeSubtitle")} actions={<><button className="primary" disabled={busy} onClick={snapshot.activeSession ? onSession : onStart}>{translate(language, snapshot.activeSession ? "goToSession" : "startSessionManually")}</button><button className="secondary" disabled={busy} onClick={onImport}>{translate(language, "import")}</button></>}/>
    <div className="home-status-line"><StatusChip tone={snapshot.sourceStatus.paused ? "warning" : snapshot.sourceStatus.active ? "positive" : "neutral"}>{translate(language, snapshot.sourceStatus.paused ? "trackerPaused" : "trackerRunning")}</StatusChip>{snapshot.activeSession && <StatusChip tone="performance">{translate(language, "currentSessionActive")} · {battleCountLabel(snapshot.activeSession.battleCount, language)}</StatusChip>}<StatusChip tone={snapshot.wn8Presentation.expectedValues.availability === "available" ? "positive" : "neutral"}>{translate(language, "wn8Data")}: {translate(language, snapshot.wn8Presentation.expectedValues.availability === "available" ? "wn8Available" : "wn8Unavailable")}</StatusChip></div>
    {hasObservedHistory ? <><div className="section-heading"><h2>{translate(language, "yourSummary")}</h2></div><div className={`home-summary-grid ${enoughTrendData ? "summary-full" : "summary-partial"}`}>
      <MetricCard className="performance form-card" icon={<MetricIcon name="performance" tone="performance"/>} label={translate(language, "currentForm")} value={formatNumber(wn8?.currentValue ?? null, language)} detail={<><span>{category ? translate(language, categoryKeys[category]) : translate(language, "wn8NotAvailable")}</span><span>{wn8 ? `${wn8.currentSampleSize}/${report?.currentBattleCount ?? 0}` : "—"}</span></>}/>
      {enoughTrendData ? <><SignalCard signal={report?.highlight ?? null} language={language} kind="positive" enoughData/><SignalCard signal={report?.lowlight ?? null} language={language} kind="negative" enoughData/></> : report ? <><ReadinessCard report={report} language={language}/><CoverageCard trend={wn8} report={report} language={language}/></> : null}
    </div><div className="home-dashboard-grid">
      <SurfaceCard variant="performance" className="trend-panel home-trend-panel"><div className="trend-panel-head"><div className="trend-title"><MetricIcon name="performance" tone="performance"/><div><span>{translate(language, "currentForm")}</span><h2>{translate(language, "recentTrends")}</h2>{trend && trend.direction !== "unavailable" && <TrendDelta direction={trend.direction} value={metric === "survival" || metric === "win_rate" ? trend.percentagePointDelta : trend.relativeDelta} language={language} unit={metric === "survival" || metric === "win_rate" ? "pp" : "%"}/>}</div></div><div className="trend-controls"><SegmentedControl label={translate(language, "trendMetricControl")} value={metric} options={metrics.map(value => ({ value, label: translate(language, metricKeys[value]) }))} onChange={setMetric}/><SegmentedControl label={translate(language, "trendRangeControl")} value={range} options={ranges.map(value => ({ value, label: translate(language, rangeKeys[value]) }))} onChange={setRange}/></div></div><TrendChart trend={trend} language={language} loading={loading} error={error}/></SurfaceCard>
      <div className="home-side-stack"><SurfaceCard variant={snapshot.activeChallenge ? "action" : "empty"} className="home-goal-card"><div className="section-heading"><h2>{translate(language, snapshot.activeChallenge ? "challengeActive" : snapshot.latestFinishedChallenge ? "lastGoal" : "noActiveGoal")}</h2>{snapshot.activeChallenge && <button className="text-action" onClick={onGoal}>{translate(language, "goToGoal")} <span aria-hidden="true">→</span></button>}</div>{snapshot.activeChallenge ? <ChallengePanel challenge={snapshot.activeChallenge} language={language} compact/> : snapshot.latestFinishedChallenge ? <ChallengePanel challenge={snapshot.latestFinishedChallenge} language={language} compact/> : <div className="goal-inline-empty"><MetricIcon name="goal" tone="action"/><p>{translate(language, "openSessionReportForGoal")}</p></div>}</SurfaceCard>
        <SurfaceCard variant="raised" className="last-session-card"><div className="section-heading"><h2>{translate(language, "lastSession")}</h2>{lastSummary && <button className="text-action" onClick={() => onOpenSession(lastSummary)}>{translate(language, "viewReport")} <span aria-hidden="true">→</span></button>}</div>{lastSummary ? <><div className="last-session-title"><strong>{formatDate(lastSummary.session.startedAt, language)}</strong><span>{battleCountLabel(lastSummary.session.battleCount, language)}</span></div><div className="last-session-instruments"><span><small>WN8</small><b>{formatNumber(lastSummary.wn8.state === "available" ? lastSummary.wn8.value : null, language)}</b><em>{lastSummary.wn8.eligibleBattles}/{lastSummary.wn8.totalBattles}</em></span><span><small>{translate(language, "damageShort")}</small><b>{formatNumber(lastSummary.metrics.averageDamage, language)}</b></span><span><small>{translate(language, "winRate")}</small><b>{formatNumber(lastSummary.metrics.winRate, language, "%")}</b><em>{lastSummary.metrics.outcomeSampleSize}/{lastSummary.metrics.analyzedBattles}</em></span></div></> : <EmptyState icon="session" title={translate(language, "lastSessionUnavailable")}/>}</SurfaceCard></div>
    </div>{recent.length > 0 && <SurfaceCard variant="raised" className="home-recent"><div className="section-heading"><h2>{translate(language, "recentBattles")}</h2></div>{recent.map(item => <RecentBattle key={item.battleId} item={item} language={language}/>)}</SurfaceCard>}</> : <SurfaceCard variant="action" className="home-fresh-start"><MetricIcon name="tracker" tone="action"/><div><span className="eyebrow">{translate(language, "trackerReady")}</span><h2>{translate(language, "playToStart")}</h2><p>{translate(language, "freshStartHelp")}</p></div></SurfaceCard>}
  </div>;
}
