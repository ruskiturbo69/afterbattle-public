import { useMemo, useState } from "react";
import { translate, type TranslationKey } from "./i18n";
import type { Language, PerformanceMetricTrend, PerformanceTrendMetric } from "./types";
import { EmptyState, TrendDelta } from "./Ui";

const metricKeys: Record<PerformanceTrendMetric, TranslationKey> = { wn8: "trendWn8", damage: "trendDamage", survival: "trendSurvival", win_rate: "trendWinRate" };
const locale = (language: Language) => language === "pl" ? "pl-PL" : "en-GB";
const compactDate = (value: number, language: Language) => new Intl.DateTimeFormat(locale(language), { day: "numeric", month: "short" }).format(value);

function formatted(value: number, metric: PerformanceTrendMetric, language: Language) {
  const suffix = metric === "survival" || metric === "win_rate" ? "%" : "";
  return `${new Intl.NumberFormat(locale(language), { maximumFractionDigits: metric === "wn8" || metric === "damage" ? 0 : 1 }).format(value)}${suffix}`;
}

export function TrendChart({ trend, language, loading = false, error = false }: { trend: PerformanceMetricTrend | null; language: Language; loading?: boolean; error?: boolean }) {
  const [active, setActive] = useState<number | null>(null);
  const geometry = useMemo(() => {
    const points = trend?.points ?? [];
    const available = points.filter(point => point.value !== null);
    if (!available.length) return { points, plotted: [] as { x: number; y: number; index: number }[], paths: [] as string[], min: 0, max: 0, ticks: [] as { y: number; value: number }[], xLabels: [] as number[] };
    const values = available.map(point => point.value as number);
    let min = Math.min(...values);
    let max = Math.max(...values);
    const naturalPadding = Math.max((max - min) * .12, Math.abs(max || min) * .025, 1);
    min = Math.max(0, min - naturalPadding);
    max += naturalPadding;
    if (min === max) max = min + 1;
    const plotLeft = 54;
    const plotRight = 764;
    const plotTop = 30;
    const plotBottom = 170;
    const x = (index: number) => plotLeft + (points.length <= 1 ? 0 : index / (points.length - 1) * (plotRight - plotLeft));
    const y = (value: number) => plotBottom - (value - min) / (max - min) * (plotBottom - plotTop);
    const plotted = points.flatMap((point, index) => point.value === null ? [] : [{ x: x(index), y: y(point.value), index }]);
    const paths: string[] = [];
    let segment: string[] = [];
    points.forEach((point, index) => {
      if (point.value === null) {
        if (segment.length > 1) paths.push(segment.join(" "));
        segment = [];
      } else {
        segment.push(`${segment.length ? "L" : "M"}${x(index).toFixed(1)} ${y(point.value).toFixed(1)}`);
      }
    });
    if (segment.length > 1) paths.push(segment.join(" "));
    const ticks = Array.from({ length: 5 }, (_, index) => ({ y: plotTop + index * (plotBottom - plotTop) / 4, value: max - index * (max - min) / 4 }));
    const xLabels = [...new Set([0, Math.floor((points.length - 1) / 2), points.length - 1])];
    return { points, plotted, paths, min, max, ticks, xLabels };
  }, [trend]);

  if (loading) return <div className="chart-state" aria-live="polite">{translate(language, "trendLoading")}</div>;
  if (error) return <EmptyState icon="performance" title={translate(language, "trendError")}/>;
  if (!trend || !geometry.plotted.length) return <EmptyState icon="performance" title={translate(language, "noTrendData")}/>;
  const metricLabel = translate(language, metricKeys[trend.metric]);
  const selected = active === null ? null : trend.points[active];
  const delta = trend.metric === "survival" || trend.metric === "win_rate" ? trend.percentagePointDelta : trend.relativeDelta;
  const unit = trend.metric === "survival" || trend.metric === "win_rate" ? "pp" : "%";
  return <div className="trend-chart-wrap"><svg className="trend-chart" viewBox="0 0 800 220" role="img" aria-label={translate(language, "trendChartLabel", { metric: metricLabel })}>
    <title>{translate(language, "trendChartLabel", { metric: metricLabel })}</title>
    {geometry.ticks.map(tick => <g key={tick.y}><line className="chart-grid" x1="54" x2="764" y1={tick.y} y2={tick.y}/><text className="chart-axis chart-axis-y" x="48" y={tick.y + 3}>{formatted(tick.value, trend.metric, language)}</text></g>)}
    {geometry.xLabels.map(index => <text key={index} className="chart-axis chart-axis-x" x={54 + (trend.points.length <= 1 ? 0 : index / (trend.points.length - 1) * 710)} y="194">{compactDate(trend.points[index]?.battleTime ?? 0, language)}</text>)}
    {geometry.paths.map((path, index) => <path className="chart-line-echo" d={path} key={`echo-${index}`}/>)}
    {geometry.paths.map((path, index) => <path className="chart-line" d={path} key={index}/>)}
    {geometry.plotted.map(point => { const source = trend.points[point.index]; const label = translate(language, "trendPointLabel", { ordinal: source.ordinal, value: formatted(source.value as number, trend.metric, language), sample: source.sampleSize }); return <circle key={source.ordinal} className={active === point.index ? "chart-point active" : "chart-point"} cx={point.x} cy={point.y} r="4" tabIndex={0} role="button" aria-label={label} onFocus={() => setActive(point.index)} onBlur={() => setActive(null)} onMouseEnter={() => setActive(point.index)} onMouseLeave={() => setActive(null)} onKeyDown={event => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); setActive(point.index); } }}/>; })}
    {selected?.value !== null && selected && <g className="chart-tooltip" transform={`translate(${Math.min(630, Math.max(58, 54 + (active ?? 0) / Math.max(1, trend.points.length - 1) * 710 - 70))} 6)`}><rect width="156" height="42" rx="7"/><text x="10" y="17">{compactDate(selected.battleTime, language)} · {formatted(selected.value, trend.metric, language)}</text><text x="10" y="33">n={selected.sampleSize} · {Math.round(selected.coverage * 100)}%</text></g>}
  </svg><div className="chart-summary-strip"><span><small>{translate(language, "currentValue")}</small><b>{trend.currentValue === null ? "—" : formatted(trend.currentValue, trend.metric, language)}</b></span><span><small>{translate(language, "previousValue")}</small><b>{trend.previousValue === null ? "—" : formatted(trend.previousValue, trend.metric, language)}</b></span><span><small>{translate(language, "changeColumn")}</small>{trend.previousValue === null || trend.direction === "unavailable" ? <em className="chart-unavailable-reason">{translate(language, "noPreviousTrendWindow")}</em> : <TrendDelta direction={trend.direction} value={delta} language={language} unit={unit}/>}</span><span><small>{translate(language, "dataCoverage")}</small><b>{trend.currentSampleSize} · {Math.round(trend.currentCoverage * 100)}%</b></span></div><div className="chart-caption"><span>{translate(language, "rollingAverage")}</span><span>{translate(language, "dataCoverage")}: {Math.round(trend.currentCoverage * 100)}%</span></div></div>;
}
