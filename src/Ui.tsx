import mark from "./assets/afterbattle-mark.svg";
import "./alpha.css";
import { translate, type TranslationKey } from "./i18n";
import type { Language, TrendDirection } from "./types";

export type IconName = "home" | "session" | "goal" | "history" | "privacy" | "settings" | "performance" | "damage" | "survival" | "win-rate" | "assist" | "tracker" | "vehicle";

const iconPaths: Record<IconName, React.ReactNode> = {
  home: <><path d="M4 10.5 12 4l8 6.5"/><path d="M6.5 9.5V20h11V9.5M9.5 20v-6h5v6"/></>,
  session: <><circle cx="12" cy="12" r="7"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M12 9v4l2.5 1.5"/></>,
  goal: <><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="m14.5 9.5 5-5M16.5 4.5h3v3"/></>,
  history: <><path d="M4 7h16M6 4h12l1 3H5zM6 7v13h12V7"/><path d="M9 11h6M9 15h4"/></>,
  privacy: <><path d="M12 3 5 6v5c0 4.5 2.8 7.8 7 10 4.2-2.2 7-5.5 7-10V6z"/><path d="M9.5 12.5 11 14l3.5-4"/></>,
  settings: <><circle cx="12" cy="12" r="3"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M18.7 5.3l-1.4 1.4M6.7 17.3l-1.4 1.4"/></>,
  performance: <><path d="M4 18V9M8 18V6M12 18v-4M16 18V9M20 18V4"/><path d="m4 12 4-3 4 5 8-9"/></>,
  damage: <><path d="m13 2-2 7H5l5 4-2 9 5-7h6l-5-4z"/></>,
  survival: <><path d="M12 3 5 6v5c0 4.5 2.8 7.8 7 10 4.2-2.2 7-5.5 7-10V6z"/><path d="M8.5 12h2l1-2 1.5 4 1-2h2"/></>,
  "win-rate": <><path d="M7 4h10v5c0 3-2.2 5-5 5s-5-2-5-5z"/><path d="M7 6H4v2c0 2 1.4 3 3.5 3M17 6h3v2c0 2-1.4 3-3.5 3M12 14v4M8.5 21h7M9 18h6"/></>,
  assist: <><path d="M8 12a4 4 0 1 1 4-4M16 12a4 4 0 1 0-4-4"/><path d="M4 20c.4-3 2.2-5 5-5M20 20c-.4-3-2.2-5-5-5M9 18h6M12 15v6"/></>,
  tracker: <><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/></>,
  vehicle: <><path d="M4 15h16l-2-6H6zM6 15v3M18 15v3M7 18h10"/><circle cx="7" cy="18" r="2"/><circle cx="17" cy="18" r="2"/><path d="M9 9V6h6v3"/></>,
};

export function Icon({ name, className = "" }: { name: IconName; className?: string }) {
  return <svg className={`ui-icon ${className}`.trim()} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">{iconPaths[name]}</svg>;
}

export function BrandMark({ decorative = true, variant = "default" }: { decorative?: boolean; variant?: "default" | "sidebar" | "compact" }) {
  return <span className={`brand-mark-frame brand-mark-${variant}`}><img className="brand-mark" src={mark} alt={decorative ? "" : "Afterbattle"} aria-hidden={decorative || undefined}/></span>;
}

export function PageHeader({ eyebrow, title, description, actions }: { eyebrow?: string; title: string; description?: string; actions?: React.ReactNode }) {
  return <header className="page-header"><div>{eyebrow && <span className="eyebrow">{eyebrow}</span>}<h1>{title}</h1>{description && <p>{description}</p>}</div>{actions && <div className="page-actions">{actions}</div>}</header>;
}

export function SurfaceCard({ className = "", variant = "default", children }: { className?: string; variant?: "default" | "raised" | "performance" | "action" | "empty"; children: React.ReactNode }) {
  return <section className={`surface-card surface-${variant} ${className}`.trim()}>{children}</section>;
}

export function MetricIcon({ name, tone = "neutral" }: { name: IconName; tone?: "neutral" | "performance" | "action" | "positive" | "negative" }) {
  return <span className={`metric-icon metric-icon-${tone}`}><Icon name={name}/></span>;
}

export function MetricCard({ label, value, detail, className = "", icon }: { label: string; value: string; detail?: React.ReactNode; className?: string; icon?: React.ReactNode }) {
  return <div className={`metric-card ${className}`.trim()}>{icon}<span>{label}</span><strong>{value}</strong>{detail && <small>{detail}</small>}</div>;
}

export function StatusChip({ tone = "neutral", children }: { tone?: "positive" | "negative" | "neutral" | "warning" | "performance"; children: React.ReactNode }) {
  return <span className={`status-chip status-${tone}`}><i aria-hidden="true"/>{children}</span>;
}

export function EmptyState({ title, help, action, icon }: { title: string; help?: string; action?: React.ReactNode; icon?: IconName }) {
  return <div className="empty-state">{icon && <MetricIcon name={icon}/>}<strong>{title}</strong>{help && <p>{help}</p>}{action}</div>;
}

export function SidebarNavItem({ active, icon, label, onClick }: { active: boolean; icon: IconName; label: string; onClick: () => void }) {
  return <button className={`nav-item ${active ? "active nav-item-active" : "nav-item-idle"}`} aria-current={active ? "page" : undefined} onClick={onClick}><Icon name={icon}/><span>{label}</span></button>;
}

export function ProgressBar({ value, max, label }: { value: number; max: number; label: string }) {
  const percent = max > 0 ? Math.min(100, Math.max(0, value / max * 100)) : 0;
  return <div className="progress-wrap"><div className="progress-label"><span>{label}</span><b>{value}/{max}</b></div><div className="progress-track" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={value}><span style={{ width: `${percent}%` }}/></div></div>;
}

export function SegmentedControl<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: readonly { value: T; label: string; ariaLabel?: string }[]; onChange: (value: T) => void }) {
  return <div className="segmented-control" role="group" aria-label={label}>{options.map(option => <button key={option.value} type="button" className={value === option.value ? "active" : ""} aria-label={option.ariaLabel} aria-pressed={value === option.value} onClick={() => onChange(option.value)}>{option.label}</button>)}</div>;
}

export function TrendDelta({ direction, value, language, unit = "%" }: { direction: TrendDirection; value: number | null; language: Language; unit?: "%" | "pp" }) {
  const key: Record<TrendDirection, TranslationKey> = { up: "trendIncrease", down: "trendDecrease", neutral: "trendNeutral", unavailable: "trendUnavailable" };
  const icon = direction === "up" ? "↑" : direction === "down" ? "↓" : "→";
  const shown = value === null ? "" : ` ${value > 0 ? "+" : ""}${new Intl.NumberFormat(language === "pl" ? "pl-PL" : "en-GB", { maximumFractionDigits: 1 }).format(value)}${unit === "pp" ? " pp" : "%"}`;
  return <span className={`trend-delta trend-${direction}`}><span aria-hidden="true">{icon}</span>{translate(language, key[direction])}{shown}</span>;
}
