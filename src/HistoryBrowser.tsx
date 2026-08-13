import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "./api";
import { BaselinePanel } from "./BaselineUi";
import { translate, type TranslationKey } from "./i18n";
import { PerformanceTrendsPanel } from "./PerformanceTrends";
import { battleCountLabel, battleOutcomePresentation, historyBattleIdentity, sessionStatusLabel, wn8Category, type Wn8Category } from "./presentation";
import { BattlePaceBadge, BattlePaceDetails } from "./BattlePaceUi";
import { MetricIcon } from "./Ui";
import type {
  AppSnapshot, BattleHistoryFilter, BattleHistoryItem, BattleHistoryPage, DataQuality,
  HistoryDataQualityFilter, HistoryWn8Filter, Language, Session, SessionWn8Presentation,
  PlayerBaselinePresentation, VehicleBaselinePresentation, VehicleHistoryOverview, VehicleHistoryReport, VehicleHistorySummary,
} from "./types";

export type HistoryTab = "sessions" | "battles" | "vehicles" | "challenges";
type VisibleHistoryTab = Exclude<HistoryTab, "challenges">;
type Filters = Pick<BattleHistoryFilter, "vehicleId" | "dataQuality" | "wn8Availability" | "dateFrom" | "dateTo">;
const PAGE_SIZE = 30;
const emptyFilters = (vehicleId: number | null = null): Filters => ({ vehicleId, dataQuality: "all", wn8Availability: "all", dateFrom: null, dateTo: null });
const locale = (language: Language) => language === "pl" ? "pl-PL" : "en-GB";
const formatNumber = (value: number | null, language: Language, suffix = "") => value === null ? "—" : `${new Intl.NumberFormat(locale(language), { maximumFractionDigits: 0 }).format(value)}${suffix}`;
const formatDate = (value: number, language: Language) => new Intl.DateTimeFormat(locale(language), { dateStyle: "medium", timeStyle: "short" }).format(value);

const formatWinRate = (value: number | null, known: number, total: number, language: Language) => {
  const shown = formatNumber(value, language, "%");
  return known < total ? `${shown} · ${known}/${total}` : shown;
};
const categoryKeys: Record<Wn8Category, TranslationKey> = { very_bad: "wn8VeryBad", bad: "wn8Bad", below_average: "wn8BelowAverage", average: "wn8Average", above_average: "wn8AboveAverage", good: "wn8Good", very_good: "wn8VeryGood", great: "wn8Great", unicum: "wn8Unicum", super_unicum: "wn8SuperUnicum" };
function Wn8({ value, language }: { value: number | null; language: Language }) {
  const category = wn8Category(value);
  const shown = value === null ? "N/A" : formatNumber(value, language);
  const categoryLabel = translate(language, category ? categoryKeys[category] : "wn8NotAvailable");
  return <span className={`wn8-pill wn8-${category ?? "na"}`} aria-label={translate(language, "wn8Accessible", { value: shown, category: categoryLabel })}><span>WN8</span><b>{shown}</b><small>{categoryLabel}</small></span>;
}
function Coverage({ value, language }: { value: SessionWn8Presentation; language: Language }) {
  return <span className="history-coverage"><small>{translate(language, "wn8Coverage")}</small><b>{value.eligibleBattles}/{value.totalBattles}</b></span>;
}
function vehicleClassLabel(summary: VehicleHistorySummary, language: Language) {
  if (summary.vehicleClass.state === "conflict") return translate(language, "vehicleClassConflict");
  const keys = { light_tank: "vehicleClassLight", medium_tank: "vehicleClassMedium", heavy_tank: "vehicleClassHeavy", tank_destroyer: "vehicleClassTankDestroyer", spg: "vehicleClassSpg", unknown: "vehicleClassUnknown" } as const;
  return translate(language, keys[summary.vehicleClass.vehicleClass]);
}
function SummaryMetrics({ summary, language }: { summary: VehicleHistorySummary; language: Language }) {
  const cells: [TranslationKey, string][] = [
    ["battles", String(summary.totalBattles)], ["winRate", formatWinRate(summary.winRate, summary.outcomeSampleSize, summary.totalBattles, language)],
    ["damage", formatNumber(summary.averageDamage, language)], ["assist", formatNumber(summary.averageAssist, language)],
    ["xp", formatNumber(summary.averageXp, language)], ["survival", formatNumber(summary.survivalRate, language, "%")],
  ];
  return <div className="metrics history-metrics">{cells.map(([key, value]) => <div className="metric" key={key}><span>{translate(language, key)}</span><strong>{value}</strong></div>)}</div>;
}

function useBattlePages(filters: Filters, enabled: boolean) {
  const [page, setPage] = useState<BattleHistoryPage>({ items: [], nextCursor: null });
  const [loading, setLoading] = useState(false);
  const request = useCallback(async (append: boolean) => {
    if (!enabled) return;
    setLoading(true);
    try {
      const cursor = append ? page.nextCursor : null;
      const next = await api.battleHistory({ ...filters, cursor, pageSize: PAGE_SIZE });
      setPage(current => ({ items: append ? [...current.items, ...next.items] : next.items, nextCursor: next.nextCursor }));
    } catch { if (!append) setPage({ items: [], nextCursor: null }); } finally { setLoading(false); }
  }, [enabled, filters, page.nextCursor]);
  useEffect(() => { if (enabled) void request(false); }, [enabled, filters.vehicleId, filters.dataQuality, filters.wn8Availability, filters.dateFrom, filters.dateTo]);
  return { page, loading, reload: () => request(false), loadMore: () => request(true) };
}

function toDateInput(value: number | null) {
  if (value === null) return "";
  const date = new Date(value);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}
function fromDateInput(value: string, end: boolean) {
  if (!value) return null;
  const [year, month, day] = value.split("-").map(Number);
  return new Date(year, month - 1, day, end ? 23 : 0, end ? 59 : 0, end ? 59 : 0, end ? 999 : 0).getTime();
}
function BattleFilters({ filters, vehicles, language, lockVehicle, onChange }: { filters: Filters; vehicles: VehicleHistorySummary[]; language: Language; lockVehicle?: boolean; onChange: (next: Filters) => void }) {
  return <div className="history-filters">
    {!lockVehicle && <label><span>{translate(language, "historyVehicles")}</span><select aria-label={translate(language, "historyVehicles")} value={filters.vehicleId ?? ""} onChange={event => onChange({ ...filters, vehicleId: event.target.value ? Number(event.target.value) : null })}><option value="">{translate(language, "allVehicles")}</option>{vehicles.map(vehicle => <option key={vehicle.vehicleId} value={vehicle.vehicleId}>{historyBattleIdentity(vehicle, language).vehicle}</option>)}</select></label>}
    <label><span>{translate(language, "allDataQualities")}</span><select aria-label={translate(language, "allDataQualities")} value={filters.dataQuality} onChange={event => onChange({ ...filters, dataQuality: event.target.value as HistoryDataQualityFilter })}><option value="all">{translate(language, "allDataQualities")}</option><option value="full">{translate(language, "qualityFull")}</option><option value="partial">{translate(language, "qualityPartial")}</option><option value="ambiguous">{translate(language, "qualityAmbiguous")}</option></select></label>
    <label><span>WN8</span><select aria-label="WN8" value={filters.wn8Availability} onChange={event => onChange({ ...filters, wn8Availability: event.target.value as HistoryWn8Filter })}><option value="all">{translate(language, "allWn8")}</option><option value="available">{translate(language, "wn8AvailableFilter")}</option><option value="unavailable">{translate(language, "wn8UnavailableFilter")}</option></select></label>
    <label><span>{translate(language, "dateFrom")}</span><input aria-label={translate(language, "dateFrom")} type="date" value={toDateInput(filters.dateFrom)} onChange={event => onChange({ ...filters, dateFrom: fromDateInput(event.target.value, false) })}/></label>
    <label><span>{translate(language, "dateTo")}</span><input aria-label={translate(language, "dateTo")} type="date" value={toDateInput(filters.dateTo)} onChange={event => onChange({ ...filters, dateTo: fromDateInput(event.target.value, true) })}/></label>
    <button className="secondary" onClick={() => onChange(emptyFilters(lockVehicle ? filters.vehicleId : null))}>{translate(language, "clearFilters")}</button>
  </div>;
}
function Quality({ value, language }: { value: DataQuality; language: Language }) {
  const key = value === "full" ? "qualityFull" : value === "partial" ? "qualityPartial" : "qualityAmbiguous";
  return <span className={`quality ${value}`}>{translate(language, key)}</span>;
}
function BattleRows({ items, language, onSelect }: { items: BattleHistoryItem[]; language: Language; onSelect: (item: BattleHistoryItem) => void }) {
  return <div className="history-battle-list">{items.map(item => {
    const identity = historyBattleIdentity(item, language);
    const result = battleOutcomePresentation(item.outcome, language);
    const survivalKey = item.survived === true ? "survived" : item.survived === false ? "destroyed" : "survivalUnknown";
    return <article className="history-battle-row" key={item.battleId} role="button" tabIndex={0} onClick={() => onSelect(item)} onKeyDown={event => { if (event.key === "Enter" || event.key === " ") onSelect(item); }}>
      <div className="battle-identity"><strong>{identity.vehicle}</strong><small>{identity.map} · {formatDate(item.battleTime, language)}</small><small>{item.sessionStartedAt ? formatDate(item.sessionStartedAt, language) : translate(language, "noSession")}</small></div>
      <span className={result.className}>{result.label}</span>
      <BattlePaceBadge pace={item.battlePace} language={language}/>
      <div className="battle-values"><span>{translate(language, "damageShort")} <b>{formatNumber(item.damage, language)}</b></span><span>{translate(language, "assist")} <b>{formatNumber(item.assist, language)}</b></span><span>Frags <b>{formatNumber(item.frags, language)}</b></span><span>XP <b>{formatNumber(item.xp, language)}</b></span><small>{translate(language, survivalKey)}</small></div>
      <Quality value={item.dataQuality} language={language}/>
      <Wn8 value={item.wn8.state === "available" ? item.wn8.value : null} language={language}/>
    </article>;
  })}</div>;
}
function HistoryBattleModal({ item, language, onClose }: { item: BattleHistoryItem; language: Language; onClose: () => void }) {
  const identity = historyBattleIdentity(item, language);
  const outcome = battleOutcomePresentation(item.outcome, language);
  return <div className="modal-backdrop" onMouseDown={onClose}><section className="modal" role="dialog" aria-modal="true" aria-label={translate(language, "paceContext")} onMouseDown={event => event.stopPropagation()}>
    <button className="close" aria-label={translate(language, "close")} onClick={onClose}>×</button>
    <span className="eyebrow">{formatDate(item.battleTime, language)}</span><h2>{identity.vehicle}</h2>
    <p className="muted battle-modal-context">{identity.map} · <span className={outcome.className}>{outcome.label}</span><BattlePaceBadge pace={item.battlePace} language={language}/></p>
    <BattlePaceDetails pace={item.battlePace} language={language} durationSeconds={item.durationSeconds}/>
  </section></div>;
}
function BattleBrowser({ vehicleId = null, vehicles, language }: { vehicleId?: number | null; vehicles: VehicleHistorySummary[]; language: Language }) {
  const [filters, setFilters] = useState(() => emptyFilters(vehicleId));
  const [selected, setSelected] = useState<BattleHistoryItem | null>(null);
  const { page, loading, loadMore } = useBattlePages(filters, true);
  return <><BattleFilters filters={filters} vehicles={vehicles} language={language} lockVehicle={vehicleId !== null} onChange={setFilters}/>{!page.items.length && !loading ? <div className="empty">{translate(language, "noFilteredBattles")}</div> : <BattleRows items={page.items} language={language} onSelect={setSelected}/>} {loading && <div className="empty">{translate(language, "historyLoading")}</div>}{page.nextCursor && <button className="secondary load-more" disabled={loading} onClick={() => void loadMore()}>{translate(language, "loadMore")}</button>}{selected && <HistoryBattleModal item={selected} language={language} onClose={() => setSelected(null)}/>}</>;
}

function VehicleReport({ report, baseline, vehicles, language, onClose }: { report: VehicleHistoryReport; baseline: VehicleBaselinePresentation | null; vehicles: VehicleHistorySummary[]; language: Language; onClose: () => void }) {
  const name = historyBattleIdentity(report.summary, language).vehicle;
  return <div className="modal-backdrop" onMouseDown={onClose}><section className="modal vehicle-report" role="dialog" aria-modal="true" aria-label={translate(language, "vehicleHistory")} onMouseDown={event => event.stopPropagation()}><button className="close" aria-label={translate(language, "close")} onClick={onClose}>×</button>
    <span className="eyebrow">{translate(language, "vehicleHistory")}</span><h2 className="vehicle-report-title">{name}</h2><p className="vehicle-class-label">{vehicleClassLabel(report.summary, language)}</p>
    <div className="vehicle-report-head"><Wn8 value={report.summary.wn8.state === "available" ? report.summary.wn8.value : null} language={language}/><Coverage value={report.summary.wn8} language={language}/><span><small>{translate(language, "firstBattle")}</small><b>{formatDate(report.summary.firstBattleAt, language)}</b></span><span><small>{translate(language, "lastBattle")}</small><b>{formatDate(report.summary.lastBattleAt, language)}</b></span></div>
    <SummaryMetrics summary={report.summary} language={language}/><PerformanceTrendsPanel language={language} vehicleId={report.summary.vehicleId}/>{baseline && <BaselinePanel presentation={baseline} language={language}/>}
    <h3>{translate(language, "vehicleSessions")}</h3><div className="vehicle-session-list">{report.sessions.map(session => <article key={session.sessionId}><div><strong>{formatDate(session.sessionStartedAt, language)}</strong><small>{sessionStatusLabel(session.sessionStatus, language)} · {battleCountLabel(session.battleCount, language)}</small></div><span>{translate(language, "damageShort")} <b>{formatNumber(session.averageDamage, language)}</b></span><span>{translate(language, "winRate")} <b>{formatWinRate(session.winRate, session.outcomeSampleSize, session.battleCount, language)}</b></span><Wn8 value={session.wn8.state === "available" ? session.wn8.value : null} language={language}/><Coverage value={session.wn8} language={language}/></article>)}</div>
    <h3>{translate(language, "vehicleBattles")}</h3><BattleBrowser vehicleId={report.summary.vehicleId} vehicles={vehicles} language={language}/>
  </section></div>;
}

function SessionHistory({ snapshot, language, onOpen }: { snapshot: AppSnapshot; language: Language; onOpen: (session: Session) => void }) {
  const ratings = new Map(snapshot.wn8Presentation.historicalSessions.map(item => [item.sessionId, item.wn8]));
  const finished = snapshot.recentSessions.filter(session => session.status !== "active");
  const availableRatings = finished.flatMap(session => { const wn8 = ratings.get(session.id); return wn8?.state === "available" && wn8.value !== null ? [wn8] : []; });
  const best = availableRatings.length ? Math.max(...availableRatings.map(value => value.value as number)) : null;
  const eligible = availableRatings.reduce((sum, value) => sum + value.eligibleBattles, 0);
  const total = availableRatings.reduce((sum, value) => sum + value.totalBattles, 0);
  return <div className="history-session-zone">{finished.length > 0 && <section className="history-summary-rail" aria-label={translate(language, "historySummary")}>
    {best !== null && <span><MetricIcon name="performance" tone="performance"/><small>{translate(language, "bestSessionWn8")}</small><b>{formatNumber(best, language)}</b></span>}
    {total > 0 && <span><MetricIcon name="tracker" tone="positive"/><small>{translate(language, "wn8Coverage")}</small><b>{eligible}/{total}</b></span>}
    <span><MetricIcon name="session" tone="action"/><small>{translate(language, "sessionCount")}</small><b>{finished.length}</b></span>
  </section>}<section className="panel session-list">{snapshot.recentSessions.length ? <><div className="session-list-head" aria-hidden="true"><span>{translate(language, "sessionDate")}</span><span>WN8</span><span>{translate(language, "wn8Coverage")}</span><span>{translate(language, "open")}</span></div>{snapshot.recentSessions.map(session => { const wn8 = ratings.get(session.id); return <button key={session.id} onClick={() => onOpen(session)}><div className="session-identity"><strong>{formatDate(session.startedAt, language)}</strong><small>{sessionStatusLabel(session.status, language)} · {battleCountLabel(session.battleCount, language)}</small></div><Wn8 value={wn8?.state === "available" ? wn8.value : null} language={language}/>{wn8 && <Coverage value={wn8} language={language}/>}<span className="open-report">{translate(language, "open")} →</span></button>; })}</> : <div className="empty">—</div>}</section></div>;
}

export function HistoryBrowser({ snapshot, language, onOpenSession, initialTab = "sessions", onOpenGoals }: { snapshot: AppSnapshot; language: Language; onOpenSession: (session: Session) => void; initialTab?: HistoryTab; onOpenGoals?: () => void }) {
  const [tab, setTab] = useState<VisibleHistoryTab>(initialTab === "challenges" ? "sessions" : initialTab);
  const [overview, setOverview] = useState<VehicleHistoryOverview | null>(null);
  const [report, setReport] = useState<VehicleHistoryReport | null>(null);
  const [playerBaseline, setPlayerBaseline] = useState<PlayerBaselinePresentation | null>(null);
  const [vehicleBaseline, setVehicleBaseline] = useState<VehicleBaselinePresentation | null>(null);
  const [loadingVehicles, setLoadingVehicles] = useState(false);
  useEffect(() => { if ((tab === "battles" || tab === "vehicles") && overview === null && !loadingVehicles) { setLoadingVehicles(true); void api.vehicleHistoryOverview().then(setOverview).catch(() => setOverview({ vehicles: [], unidentifiedBattleCount: 0 })).finally(() => setLoadingVehicles(false)); } }, [tab, overview, loadingVehicles]);
  useEffect(() => { void api.playerBaseline().then(setPlayerBaseline).catch(() => setPlayerBaseline(null)); }, []);
  const vehicles = overview?.vehicles ?? [];
  useEffect(() => { if (initialTab === "challenges") onOpenGoals?.(); }, [initialTab, onOpenGoals]);
  const tabs: [VisibleHistoryTab, TranslationKey][] = [["sessions", "historySessions"], ["battles", "historyBattles"], ["vehicles", "historyVehicles"]];
  const openVehicle = async (vehicleId: number) => { try { const [nextReport, nextBaseline] = await Promise.all([api.vehicleHistoryReport(vehicleId), api.vehicleBaseline(vehicleId)]); setReport(nextReport); setVehicleBaseline(nextBaseline); } catch { setReport(null); setVehicleBaseline(null); } };
  return <><div className="page-head"><div><span className="eyebrow">{translate(language, "sessionOverview")}</span><h1>{translate(language, "history")}</h1></div></div><div className="history-tabs" role="tablist">{tabs.map(([id, key]) => <button role="tab" aria-selected={tab === id} className={tab === id ? "active" : ""} key={id} onClick={() => setTab(id)}>{translate(language, key)}</button>)}</div>
    {tab === "vehicles" && playerBaseline && <BaselinePanel presentation={playerBaseline} language={language}/>}
    {tab === "sessions" && <SessionHistory snapshot={snapshot} language={language} onOpen={onOpenSession}/>}
    {tab === "battles" && (loadingVehicles ? <div className="empty">{translate(language, "historyLoading")}</div> : <section className="panel history-browser"><BattleBrowser vehicles={vehicles} language={language}/></section>)}
    {tab === "vehicles" && <section className="vehicle-grid">{loadingVehicles ? <div className="empty">{translate(language, "historyLoading")}</div> : vehicles.length ? vehicles.map(vehicle => <button className="vehicle-card" key={vehicle.vehicleId} onClick={() => void openVehicle(vehicle.vehicleId)}><div><strong>{historyBattleIdentity(vehicle, language).vehicle}</strong><small className="vehicle-class-label">{vehicleClassLabel(vehicle, language)}</small><small>{translate(language, "lastBattle")}: {formatDate(vehicle.lastBattleAt, language)}</small></div><Wn8 value={vehicle.wn8.state === "available" ? vehicle.wn8.value : null} language={language}/><Coverage value={vehicle.wn8} language={language}/><span><b>{battleCountLabel(vehicle.totalBattles, language)}</b><small>{translate(language, "sessionCount")}: {vehicle.sessionCount}</small></span><span>{translate(language, "damageShort")} <b>{formatNumber(vehicle.averageDamage, language)}</b></span></button>) : <div className="empty">{translate(language, "vehicleOverviewEmpty")}</div>}{overview && overview.unidentifiedBattleCount > 0 && <p className="muted unidentified">{translate(language, "unidentifiedBattles")}: {overview.unidentifiedBattleCount}</p>}</section>}
    {report && <VehicleReport report={report} baseline={vehicleBaseline} vehicles={vehicles} language={language} onClose={() => { setReport(null); setVehicleBaseline(null); }}/>}</>;
}
