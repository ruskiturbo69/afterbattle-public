import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import { translate, type TranslationKey } from "./i18n";
import type { Language, PerformanceMetricTrend, PerformanceTrendMetric, PerformanceTrendRange, PerformanceTrendReport } from "./types";
import { SegmentedControl, SurfaceCard, TrendDelta } from "./Ui";
import { TrendChart } from "./TrendChart";

export const metricKeys: Record<PerformanceTrendMetric, TranslationKey> = { wn8: "trendWn8", damage: "trendDamage", survival: "trendSurvival", win_rate: "trendWinRate" };
export const rangeKeys: Record<PerformanceTrendRange, TranslationKey> = { last10: "trendLast10", last30: "trendLast30", last100: "trendLast100" };
const metricOptions: PerformanceTrendMetric[] = ["wn8", "damage", "survival", "win_rate"];
const rangeOptions: PerformanceTrendRange[] = ["last10", "last30", "last100"];

export function usePerformanceTrends(vehicleId: number | null) {
  const [range, setRange] = useState<PerformanceTrendRange>("last30");
  const [report, setReport] = useState<PerformanceTrendReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(false);
  const request = useRef(0);
  const autoAdjusted = useRef(false);
  useEffect(() => {
    const generation = ++request.current;
    setLoading(true);
    setError(false);
    void api.performanceTrends(range, vehicleId).then(result => {
      if (generation !== request.current) return;
      if (!autoAdjusted.current && range === "last30" && result.currentBattleCount < 30) {
        autoAdjusted.current = true;
        setRange("last10");
        return;
      }
      setReport(result);
    }).catch(() => {
      if (generation === request.current) { setError(true); setReport(null); }
    }).finally(() => { if (generation === request.current) setLoading(false); });
    return () => { request.current += 1; };
  }, [range, vehicleId]);
  return { range, setRange, report, loading, error };
}

export function PerformanceTrendsPanel({ language, vehicleId = null, title }: { language: Language; vehicleId?: number | null; title?: string }) {
  const [metric, setMetric] = useState<PerformanceTrendMetric>("wn8");
  const { range, setRange, report, loading, error } = usePerformanceTrends(vehicleId);
  const trend: PerformanceMetricTrend | null = report?.metrics.find(item => item.metric === metric) ?? null;
  const delta = trend ? (metric === "survival" || metric === "win_rate" ? trend.percentagePointDelta : trend.relativeDelta) : null;
  return <SurfaceCard variant="performance" className="trend-panel"><div className="trend-panel-head"><div><span className="eyebrow">{translate(language, "currentForm")}</span><h2>{title ?? translate(language, "recentTrends")}</h2>{trend && <TrendDelta direction={trend.direction} value={delta} language={language} unit={metric === "survival" || metric === "win_rate" ? "pp" : "%"}/>}</div><div className="trend-controls"><SegmentedControl label={translate(language, "trendMetricControl")} value={metric} options={metricOptions.map(value => ({ value, label: translate(language, metricKeys[value]) }))} onChange={setMetric}/><SegmentedControl label={translate(language, "trendRangeControl")} value={range} options={rangeOptions.map(value => ({ value, label: translate(language, rangeKeys[value]) }))} onChange={setRange}/></div></div><TrendChart trend={trend} language={language} loading={loading} error={error}/></SurfaceCard>;
}
