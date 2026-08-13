import { useEffect, useState } from "react";
import { translate, type TranslationKey } from "./i18n";
import { battleCountLabel, historyBattleIdentity, wn8Category, type Wn8Category } from "./presentation";
import { SessionInsightsPanel } from "./SessionInsightsUi";
import type { BaselineConfidence, BaselineDelta, BaselineWindowKind, BaselineWindowResult, Language, PlayerBaselinePresentation, SessionBaselineComparison, VehicleBaselinePresentation, VehicleSessionBaselineComparison, Wn8Exclusions } from "./types";

const locale = (language: Language) => language === "pl" ? "pl-PL" : "en-GB";
const number = (value: number | null, language: Language, digits = 0) => value === null ? "—" : new Intl.NumberFormat(locale(language), { maximumFractionDigits: digits }).format(value);
const confidenceKeys: Record<BaselineConfidence, TranslationKey> = { insufficient: "baselineInsufficient", preliminary: "baselinePreliminary", useful: "baselineUseful", reliable: "baselineReliable", stable: "baselineStable" };
const windowKeys: Record<BaselineWindowKind, TranslationKey> = { last10: "baselineLast10", last30: "baselineLast30", last100: "baselineLast100" };
const sourceKeys: Record<BaselineWindowKind, TranslationKey> = { last10: "baselineSourceLast10", last30: "baselineSourceLast30", last100: "baselineSourceLast100" };
const categoryKeys: Record<Wn8Category, TranslationKey> = { very_bad: "wn8VeryBad", bad: "wn8Bad", below_average: "wn8BelowAverage", average: "wn8Average", above_average: "wn8AboveAverage", good: "wn8Good", very_good: "wn8VeryGood", great: "wn8Great", unicum: "wn8Unicum", super_unicum: "wn8SuperUnicum" };
const exclusionKeys: [keyof Wn8Exclusions, TranslationKey][] = [
  ["partialOrIncomplete", "baselineExcludedPartial"],
  ["unsupportedFeatureSchema", "baselineExcludedSchema"],
  ["vehicleIdConflict", "baselineExcludedVehicleConflict"],
  ["missingVehicleId", "baselineExcludedVehicleId"],
  ["vehicleNotInExpectedValues", "baselineExcludedExpectedValues"],
  ["missingDamage", "baselineExcludedDamage"],
  ["missingFrags", "baselineExcludedFrags"],
  ["missingSpots", "baselineExcludedSpots"],
  ["missingDefense", "baselineExcludedDefense"],
  ["missingResult", "baselineExcludedResult"],
  ["invalidNumericInput", "baselineExcludedNumeric"],
];

export function selectDefaultBaselineWindow(windows: BaselineWindowResult[]): BaselineWindowKind {
  const last10 = windows.find(item => item.window === "last10");
  const last30 = windows.find(item => item.window === "last30");
  if ((last30?.eligibleBattles ?? 0) >= 30) return "last30";
  if ((last10?.eligibleBattles ?? 0) >= 10) return "last10";
  return last10?.window ?? last30?.window ?? windows[0]?.window ?? "last10";
}

function BaselineWn8({ value, language }: { value: number | null; language: Language }) {
  const category = wn8Category(value);
  const shown = value === null ? "N/A" : number(value, language);
  const categoryLabel = translate(language, category ? categoryKeys[category] : "wn8NotAvailable");
  return <span className={`wn8-pill wn8-${category ?? "na"}`} aria-label={translate(language, "wn8Accessible", { value: shown, category: categoryLabel })}><span>WN8</span><b>{shown}</b><small>{categoryLabel}</small></span>;
}

function WindowTabs({ windows, selected, language, onSelect }: { windows: BaselineWindowResult[]; selected: BaselineWindowKind; language: Language; onSelect: (window: BaselineWindowKind) => void }) {
  return <div className="baseline-windows" role="tablist">{windows.map(item => <button key={item.window} role="tab" aria-selected={item.window === selected} className={item.window === selected ? "active" : ""} onClick={() => onSelect(item.window)}>{translate(language, windowKeys[item.window])}</button>)}</div>;
}

function MainMetric({ label, value }: { label: string; value: string }) {
  return <span className="norm-main-metric"><small>{label}</small><b>{value}</b></span>;
}

function AdditionalWindowMetrics({ window, language }: { window: BaselineWindowResult; language: Language }) {
  return <div className="baseline-metrics additional-baseline-metrics">
    <MainMetric label={translate(language, "assist")} value={number(window.averageAssist.value, language)}/>
    <MainMetric label={translate(language, "frags")} value={number(window.averageFrags.value, language, 2)}/>
    <MainMetric label={translate(language, "xp")} value={number(window.averageXp.value, language)}/>
  </div>;
}

function NormalizedMetrics({ window, language }: { window: BaselineWindowResult; language: Language }) {
  const values: [TranslationKey, number | null][] = [["normalizedDamage", window.normalized.damage], ["normalizedFrags", window.normalized.frags], ["normalizedSpots", window.normalized.spots], ["normalizedDefense", window.normalized.defense], ["normalizedWin", window.normalized.win]];
  return <div className="normalized-metrics"><small>{translate(language, "normalizedMetrics")}</small><p>{translate(language, "normalizedExplanation")}</p><div>{values.map(([key, value]) => <span key={key}><small>{translate(language, key)}</small><b>{value === null ? "—" : `${number(value * 100, language)}%`}</b></span>)}</div></div>;
}

function formatCutoff(cutoff: number, language: Language) {
  return new Intl.DateTimeFormat(locale(language), { dateStyle: "medium", timeStyle: "short" }).format(new Date(cutoff * 1_000));
}

function BaselineMethodology({ window, language }: { window: BaselineWindowResult; language: Language }) {
  return <div className="norm-methodology">
    <div className="technical-coverage">
      <span><small>{translate(language, "eligibleCandidates")}</small><b>{window.eligibleBattles}/{window.candidateBattles}</b></span>
      <span><small>{translate(language, "technicalWn8Coverage")}</small><b>{window.wn8.eligibleBattles}/{window.wn8.totalBattles}</b></span>
    </div>
    <div className="baseline-exclusions"><small>{translate(language, "exclusionCounts")}</small><dl>{exclusionKeys.map(([key, label]) => <div key={key}><dt>{translate(language, label)}</dt><dd>{window.wn8.exclusions[key]}</dd></div>)}</dl></div>
    <NormalizedMetrics window={window} language={language}/>
    <dl className="baseline-metadata">
      <div><dt>{translate(language, "formulaVersion")}</dt><dd>{window.formulaVersion}</dd></div>
      <div><dt>{translate(language, "snapshotVersion")}</dt><dd>{window.snapshotSourceVersion ?? "—"}</dd></div>
      <div><dt>{translate(language, "snapshotHash")}</dt><dd>{window.snapshotSha256 ?? "—"}</dd></div>
      <div><dt>{translate(language, "baselineCutoff")}</dt><dd>{formatCutoff(window.cutoff, language)}</dd></div>
      <div><dt>{translate(language, "baselineVersion")}</dt><dd>{window.baselineVersion}</dd></div>
    </dl>
  </div>;
}

function DisclosureButton({ open, language, methodology = false, onClick }: { open: boolean; language: Language; methodology?: boolean; onClick: () => void }) {
  const key = methodology ? (open ? "hideMethodology" : "showMethodology") : (open ? "lessStatistics" : "moreStatistics");
  return <button className="secondary norm-details-toggle" aria-expanded={open} onClick={onClick}>{translate(language, key)}</button>;
}

function baselineTitle(confidence: BaselineConfidence, vehicle: boolean): TranslationKey {
  if (confidence === "insufficient") return vehicle ? "vehicleResultsSoFar" : "resultsSoFar";
  if (confidence === "preliminary") return vehicle ? "preliminaryVehicleNorm" : "preliminaryNorm";
  return vehicle ? "vehicleNorm" : "typicalLevel";
}

function sourceDescription(window: BaselineWindowResult, language: Language) {
  if (window.confidence === "insufficient") return translate(language, "baselineSourceSoFar", { count: qualifyingBattleCountLabel(window.eligibleBattles, language) });
  return translate(language, sourceKeys[window.window]);
}

function qualifyingBattleCountLabel(count: number, language: Language) {
  if (language === "en") return `${count} qualifying ${count === 1 ? "battle" : "battles"}`;
  const mod10 = Math.abs(count) % 10;
  const mod100 = Math.abs(count) % 100;
  if (count === 1) return "1 kwalifikująca bitwa";
  if (mod10 >= 2 && mod10 <= 4 && !(mod100 >= 12 && mod100 <= 14)) return `${count} kwalifikujące bitwy`;
  return `${count} kwalifikujących bitew`;
}

function simpleCoverageTarget(window: BaselineWindowResult) {
  return window.window === "last10" ? 10 : window.window === "last30" ? 30 : 100;
}

export function BaselinePanel({ presentation, language }: { presentation: PlayerBaselinePresentation | VehicleBaselinePresentation; language: Language }) {
  const vehicle = "vehicleId" in presentation;
  const automatic = selectDefaultBaselineWindow(presentation.windows);
  const [selected, setSelected] = useState<BaselineWindowKind>(automatic);
  const [statisticsOpen, setStatisticsOpen] = useState(false);
  const [methodologyOpen, setMethodologyOpen] = useState(false);
  useEffect(() => { setSelected(automatic); setStatisticsOpen(false); setMethodologyOpen(false); }, [automatic, presentation.cutoff]);
  const window = presentation.windows.find(item => item.window === selected) ?? presentation.windows[0];
  if (!window) return null;
  const title = translate(language, baselineTitle(window.confidence, vehicle));
  const sample = `${translate(language, confidenceKeys[window.confidence])} · ${battleCountLabel(window.eligibleBattles, language)}`;
  const remaining = Math.max(0, 10 - window.eligibleBattles);
  return <section className={`baseline-panel norm-card ${vehicle ? "vehicle-norm" : "player-norm"}`} aria-label={title}>
    <div className="norm-heading"><div><span className="eyebrow">{title}</span><strong>{sample}</strong><small>{sourceDescription(window, language)}</small></div><BaselineWn8 value={window.wn8.state === "available" ? window.wn8.value : null} language={language}/></div>
    <div className="norm-main-metrics">
      <MainMetric label={translate(language, "damage")} value={number(window.averageDamage.value, language)}/>
      <MainMetric label={translate(language, "survival")} value={window.survivalRate.value === null ? "—" : `${number(window.survivalRate.value, language)}%`}/>
      <MainMetric label={translate(language, "winRate")} value={window.winRate.value === null ? "—" : `${number(window.winRate.value, language)}%`}/>
    </div>
    {window.confidence === "insufficient" && <div className="norm-progress"><strong>{translate(language, "battlesToPreliminaryNorm", { count: window.eligibleBattles })}</strong><p>{translate(language, vehicle ? "playMoreVehicleBattles" : "playMoreBattles", { count: remaining })}</p></div>}
    {window.confidence === "preliminary" && <p className="norm-confidence-note">{translate(language, "preliminarySampleWarning")}</p>}
    <div className="norm-disclosures">
      <DisclosureButton open={statisticsOpen} language={language} onClick={() => setStatisticsOpen(value => !value)}/>
      <DisclosureButton open={methodologyOpen} language={language} methodology onClick={() => setMethodologyOpen(value => !value)}/>
    </div>
    {statisticsOpen && <div className="norm-secondary"><WindowTabs windows={presentation.windows} selected={selected} language={language} onSelect={setSelected}/><p className="simple-coverage">{translate(language, "simpleWn8Coverage", { eligible: window.eligibleBattles, target: simpleCoverageTarget(window) })}</p><AdditionalWindowMetrics window={window} language={language}/></div>}
    {methodologyOpen && <BaselineMethodology window={window} language={language}/>}
  </section>;
}

function deltaValue(delta: BaselineDelta, language: Language, percentagePoints = false) {
  const value = percentagePoints ? delta.absoluteDelta : delta.relativeDeltaPercent;
  return value === null ? "—" : `${value > 0 ? "+" : ""}${number(value, language, 1)}${percentagePoints ? " pp" : "%"}`;
}

function DeltaText({ label, delta, language, percentagePoints = false }: { label: string; delta: BaselineDelta; language: Language; percentagePoints?: boolean }) {
  const shown = deltaValue(delta, language, percentagePoints);
  return <span className={`norm-delta delta-${delta.comparisonState}`} aria-label={`${label}: ${shown}, ${translate(language, "relativeToNorm")}`} title={translate(language, "relativeToNorm")}>{shown}</span>;
}

function metricValue(value: number | null, language: Language, percent = false) {
  return value === null ? "—" : `${number(value, language)}${percent ? "%" : ""}`;
}

function ComparisonRow({ label, delta, language, percentagePoints = false, percentValue = false }: { label: string; delta: BaselineDelta; language: Language; percentagePoints?: boolean; percentValue?: boolean }) {
  return <div className="session-norm-row" role="row"><span role="cell">{label}</span><b role="cell">{metricValue(delta.currentValue, language, percentValue)}</b><b role="cell">{metricValue(delta.baselineValue, language, percentValue)}</b><span role="cell"><DeltaText label={label} delta={delta} language={language} percentagePoints={percentagePoints}/></span></div>;
}

function ComparisonTable({ comparison, language, additional = false }: { comparison: VehicleSessionBaselineComparison; language: Language; additional?: boolean }) {
  return <div className="session-norm-table" role="table" aria-label={translate(language, "sessionComparisonTable")}>
    <div className="session-norm-header" role="row"><b role="columnheader">{translate(language, "metricColumn")}</b><b role="columnheader">{translate(language, "thisSession")}</b><b role="columnheader">{translate(language, "yourBaseline")}</b><b role="columnheader">{translate(language, "changeColumn")}</b></div>
    <ComparisonRow label="WN8" delta={comparison.wn8} language={language}/>
    <ComparisonRow label={translate(language, "damageShort")} delta={comparison.damage} language={language}/>
    <ComparisonRow label={translate(language, "survival")} delta={comparison.survivalRate} language={language} percentagePoints percentValue/>
    {additional && <><ComparisonRow label={translate(language, "winRate")} delta={comparison.winRate} language={language} percentagePoints percentValue/><ComparisonRow label={translate(language, "assist")} delta={comparison.assist} language={language}/></>}
  </div>;
}

function CurrentSessionResults({ comparison, language }: { comparison: VehicleSessionBaselineComparison; language: Language }) {
  return <div className="current-vehicle-results"><strong>{translate(language, "thisSession")}</strong><div><MainMetric label="WN8" value={metricValue(comparison.wn8.currentValue, language)}/><MainMetric label={translate(language, "damage")} value={metricValue(comparison.damage.currentValue, language)}/></div></div>;
}

function ConfidenceNotice({ confidence, language }: { confidence: BaselineConfidence; language: Language }) {
  if (confidence === "preliminary") return <p className="norm-confidence-note">{translate(language, "comparisonPreliminary")}</p>;
  return null;
}

function insufficientComparisonText(count: number, language: Language) {
  return count === 0 ? translate(language, "noEarlierBattles") : translate(language, "tooFewEarlierBattles", { count });
}

function BaselineTechnicalSummary({ window, language }: { window: BaselineWindowResult; language: Language }) {
  return <BaselineMethodology window={window} language={language}/>;
}

function vehicleCountLabel(count: number, language: Language) {
  if (language === "en") return `${count} ${count === 1 ? "vehicle" : "vehicles"}`;
  const mod10 = count % 10;
  const mod100 = count % 100;
  const noun = count === 1 ? "czołg" : mod10 >= 2 && mod10 <= 4 && !(mod100 >= 12 && mod100 <= 14) ? "czołgi" : "czołgów";
  return `${count} ${noun}`;
}

function CompactVehicleComparison({ comparison, language, showAdditional }: { comparison: VehicleSessionBaselineComparison; language: Language; showAdditional: boolean }) {
  const identity = historyBattleIdentity(comparison, language).vehicle;
  const eligible = comparison.baseline.eligibleBattles;
  const comparable = eligible >= 10;
  return <details className={`compact-vehicle-comparison ${comparable ? "" : "comparison-insufficient"}`}>
    <summary><span><strong>{identity}</strong><small>{comparable ? `${translate(language, confidenceKeys[comparison.baseline.confidence])} · ${battleCountLabel(eligible, language)}` : insufficientComparisonText(eligible, language)}</small></span><span className="compact-current-result">{translate(language, "thisSession")}: WN8 {metricValue(comparison.wn8.currentValue, language)} · {translate(language, "damageShort")} {metricValue(comparison.damage.currentValue, language)}</span>{comparable && <span className="compact-deltas">WN8 <DeltaText label="WN8" delta={comparison.wn8} language={language}/> · {translate(language, "damageShort")} <DeltaText label={translate(language, "damageShort")} delta={comparison.damage} language={language}/></span>}</summary>
    {comparable ? <><ComparisonTable comparison={comparison} language={language} additional={showAdditional}/><ConfidenceNotice confidence={comparison.baseline.confidence} language={language}/></> : <CurrentSessionResults comparison={comparison} language={language}/>}
  </details>;
}

function NormalizedDeltaMethodology({ comparison, language }: { comparison: SessionBaselineComparison; language: Language }) {
  const rows: [TranslationKey, BaselineDelta][] = [["normalizedDamage", comparison.globalNormalized.damage], ["normalizedFrags", comparison.globalNormalized.frags], ["normalizedSpots", comparison.globalNormalized.spots], ["normalizedDefense", comparison.globalNormalized.defense], ["normalizedWin", comparison.globalNormalized.win]];
  return <div className="normalized-delta-methodology"><small>{translate(language, "normalizedMetrics")}</small><p>{translate(language, "normalizedExplanation")}</p><dl>{rows.map(([key, delta]) => <div key={key}><dt>{translate(language, key)}</dt><dd>{metricValue(delta.currentValue, language, false)} / {metricValue(delta.baselineValue, language, false)}</dd></div>)}</dl></div>;
}

export function SessionBaselinePanel({ comparison, language }: { comparison: SessionBaselineComparison; language: Language }) {
  const [statisticsOpen, setStatisticsOpen] = useState(false);
  const [methodologyOpen, setMethodologyOpen] = useState(false);
  useEffect(() => { setStatisticsOpen(false); setMethodologyOpen(false); }, [comparison.sessionId]);
  if (comparison.kind === "no_comparable_battles") return <section className="baseline-panel session-norm"><span className="eyebrow">{translate(language, "sessionVsNorm")}</span><div className="norm-progress"><strong>{translate(language, "notEnoughDataYet")}</strong><p>{translate(language, "noEarlierBattles")}</p></div><SessionInsightsPanel insights={comparison.insights} language={language}/></section>;
  const mixed = comparison.kind === "multi_vehicle";
  if (mixed) return <section className="baseline-panel session-norm mixed-session-norm">
    <div className="norm-heading"><div><span className="eyebrow">{translate(language, "sessionVsNorm")}</span><strong>{translate(language, "multiVehicleCount", { count: vehicleCountLabel(comparison.vehicles.length, language) })}</strong><small>{translate(language, "comparePerVehicleHelp")}</small></div></div>
    <div className="compact-vehicle-list">{comparison.vehicles.map(vehicle => <CompactVehicleComparison key={vehicle.vehicleId} comparison={vehicle} language={language} showAdditional={statisticsOpen}/>)}</div>
    <SessionInsightsPanel insights={comparison.insights} language={language}/>
    <div className="norm-disclosures"><DisclosureButton open={statisticsOpen} language={language} onClick={() => setStatisticsOpen(value => !value)}/><DisclosureButton open={methodologyOpen} language={language} methodology onClick={() => setMethodologyOpen(value => !value)}/></div>
    {methodologyOpen && <div className="mixed-technical"><NormalizedDeltaMethodology comparison={comparison} language={language}/><BaselineTechnicalSummary window={comparison.globalBaseline} language={language}/></div>}
  </section>;
  const vehicle = comparison.vehicles[0];
  if (!vehicle) return null;
  const eligible = vehicle.baseline.eligibleBattles;
  const comparable = eligible >= 10;
  return <section className={`baseline-panel session-norm ${comparable ? "" : "comparison-insufficient"}`}>
    <div className="norm-heading"><div><span className="eyebrow">{translate(language, "sessionVsNorm")}</span><strong>{historyBattleIdentity(vehicle, language).vehicle}</strong><small>{comparable ? `${translate(language, confidenceKeys[vehicle.baseline.confidence])} · ${battleCountLabel(eligible, language)} · ${translate(language, "beforeThisSession")}` : insufficientComparisonText(eligible, language)}</small></div></div>
    {comparable ? <>
      <ComparisonTable comparison={vehicle} language={language} additional={statisticsOpen}/>
      <ConfidenceNotice confidence={vehicle.baseline.confidence} language={language}/>
    </> : <CurrentSessionResults comparison={vehicle} language={language}/>}
    <SessionInsightsPanel insights={comparison.insights} language={language}/>
    <div className="norm-disclosures">{comparable && <DisclosureButton open={statisticsOpen} language={language} onClick={() => setStatisticsOpen(value => !value)}/>}<DisclosureButton open={methodologyOpen} language={language} methodology onClick={() => setMethodologyOpen(value => !value)}/></div>
    {methodologyOpen && <BaselineTechnicalSummary window={vehicle.baseline} language={language}/>}
  </section>;
}
