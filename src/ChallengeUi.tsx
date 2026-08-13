import { useEffect, useState } from "react";
import { api, AppCommandError } from "./api";
import { translate, type TranslationKey } from "./i18n";
import { vehicleDisplayName } from "./presentation";
import { EmptyState, ProgressBar } from "./Ui";
import type {
  BaselineConfidence,
  BaselineWindowKind,
  ChallengeHistoryPage,
  ChallengePresentation,
  ChallengeSuggestion,
  ChallengeSuggestionUnavailableReason,
  ChallengeType,
  Language,
  VehicleClass,
} from "./types";

const PAGE_SIZE = 20;
const locale = (language: Language) => language === "pl" ? "pl-PL" : "en-GB";
const number = (value: number, language: Language) => new Intl.NumberFormat(locale(language), { maximumFractionDigits: 0 }).format(value);
const date = (value: number, language: Language) => new Intl.DateTimeFormat(locale(language), { dateStyle: "medium", timeStyle: "short" }).format(value);

const typeKeys: Record<ChallengeType, TranslationKey> = {
  damage_consistency: "challengeDamage",
  effective_survival: "challengeSurvival",
  spotting_assist_consistency: "challengeSpotting",
  stun_assist_consistency: "challengeStun",
};
const classKeys: Record<VehicleClass, TranslationKey> = {
  light_tank: "vehicleClassLight",
  medium_tank: "vehicleClassMedium",
  heavy_tank: "vehicleClassHeavy",
  tank_destroyer: "vehicleClassTankDestroyer",
  spg: "vehicleClassSpg",
  unknown: "vehicleClassUnknown",
};
const unavailableKeys: Record<ChallengeSuggestionUnavailableReason, TranslationKey> = {
  insufficient_data: "challengeInsufficient",
  no_supported_negative_signal: "challengeNoSignal",
  vehicle_class_unavailable: "challengeClassUnavailable",
  active_challenge_exists: "challengeAlreadyActive",
};
const allowed: Record<VehicleClass, readonly ChallengeType[]> = {
  light_tank: ["spotting_assist_consistency", "effective_survival", "damage_consistency"],
  medium_tank: ["damage_consistency", "effective_survival", "spotting_assist_consistency"],
  heavy_tank: ["damage_consistency", "effective_survival"],
  tank_destroyer: ["damage_consistency", "effective_survival"],
  spg: ["stun_assist_consistency", "damage_consistency"],
  unknown: [],
};
const confidenceKeys: Record<BaselineConfidence, TranslationKey> = {
  insufficient: "baselineInsufficient", preliminary: "baselinePreliminary", useful: "baselineUseful",
  reliable: "baselineReliable", stable: "baselineStable",
};
const windowKeys: Record<BaselineWindowKind, TranslationKey> = {
  last10: "baselineLast10", last30: "baselineLast30", last100: "baselineLast100",
};

type PresentableChallenge = Pick<ChallengePresentation, "vehicleClass" | "challengeType" | "thresholdValue" | "contributionFloor"> | Pick<ChallengeSuggestion, "vehicleClass" | "challengeType" | "thresholdValue" | "contributionFloor">;

export function isPresentableChallenge(value: PresentableChallenge) {
  if (!allowed[value.vehicleClass].includes(value.challengeType)) return false;
  if (value.challengeType === "effective_survival") {
    return value.thresholdValue === null
      && value.contributionFloor !== null
      && Number.isFinite(value.contributionFloor)
      && value.contributionFloor >= 1;
  }
  return value.contributionFloor === null
    && value.thresholdValue !== null
    && Number.isFinite(value.thresholdValue)
    && value.thresholdValue >= 1;
}

function condition(value: Pick<ChallengePresentation, "challengeType" | "thresholdValue" | "contributionFloor"> | Pick<ChallengeSuggestion, "challengeType" | "thresholdValue" | "contributionFloor">, language: Language) {
  if (value.challengeType === "effective_survival") return translate(language, "challengeSurvivalCondition", { value: number(value.contributionFloor ?? 0, language) });
  if (value.challengeType === "spotting_assist_consistency") return translate(language, "challengeSpottingCondition", { value: number(value.thresholdValue ?? 0, language) });
  if (value.challengeType === "stun_assist_consistency") return translate(language, "challengeStunCondition", { value: number(value.thresholdValue ?? 0, language) });
  return translate(language, "challengeDamageCondition", { value: number(value.thresholdValue ?? 0, language) });
}

function classLabel(value: VehicleClass, language: Language) {
  return translate(language, classKeys[value]);
}

export function ChallengeSuggestionsPanel({ sessionId, active, language, onChanged }: { sessionId: string; active: boolean; language: Language; onChanged: () => void }) {
  const [suggestions, setSuggestions] = useState<ChallengeSuggestion[]>([]);
  const [reason, setReason] = useState<ChallengeSuggestionUnavailableReason | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [error, setError] = useState<TranslationKey | null>(null);
  const [busy, setBusy] = useState(false);

  const load = async (preserveError = false) => {
    if (active) {
      setSuggestions([]);
      setReason("active_challenge_exists");
      return;
    }
    try {
      const response = await api.challengeSuggestions(sessionId);
      setSuggestions(response.suggestions.filter(isPresentableChallenge).slice(0, 2));
      setReason(response.unavailableReason);
      if (!preserveError) setError(null);
    } catch {
      setSuggestions([]);
      setReason("insufficient_data");
    }
  };
  useEffect(() => { setDismissed(false); void load(); }, [sessionId, active]);

  const start = async (suggestionId: string) => {
    setBusy(true);
    setError(null);
    try {
      await api.startVehicleChallenge(sessionId, suggestionId);
      onChanged();
    } catch (caught) {
      const code = caught instanceof AppCommandError ? caught.code : "";
      setError(code === "stale_suggestion" ? "challengeStale" : code === "challenge_already_active" ? "challengeAlreadyActive" : "challengeInsufficient");
      await load(code === "stale_suggestion");
    } finally {
      setBusy(false);
    }
  };

  if (dismissed) return null;
  if (!suggestions.length) {
    if (!reason && !error) return null;
    return <section className="panel challenge-suggestions challenge-empty"><h2>{translate(language, "challengeNextGoal")}</h2><p>{translate(language, error ?? unavailableKeys[reason ?? "insufficient_data"])}</p>{error === "challengeStale" && <button className="secondary" onClick={() => void load()}>{translate(language, "challengeRefresh")}</button>}</section>;
  }
  return <section className="panel challenge-suggestions"><div className="section-heading"><h2>{translate(language, "challengeNextGoal")}</h2></div><div className="challenge-suggestion-grid">{suggestions.map(item => <article className="challenge-card" key={item.suggestionId}><div><span className="eyebrow">{translate(language, "challengeNextFive")}</span><h3>{translate(language, typeKeys[item.challengeType])}</h3><p><strong>{vehicleDisplayName(item, language)}</strong> · {classLabel(item.vehicleClass, language)}</p></div><dl><div><dt>{translate(language, "challengeRequiredSuccesses")}</dt><dd>{item.requiredSuccesses}/{item.targetBattles}</dd></div><div><dt>{translate(language, "challengeCondition")}</dt><dd>{condition(item, language)}</dd></div><div><dt>{translate(language, "challengeFrozenNorm")}</dt><dd>{number(item.frozenBaselineValue, language)}</dd></div></dl><p>{translate(language, "challengeEvidence")}</p>{item.challengeType === "effective_survival" && <p className="muted">{translate(language, "challengeSurvivalExplanation")}</p>}<small>{translate(language, "challengeBaselineFrozenHelp")}</small><div className="challenge-actions"><button className="primary" disabled={busy} onClick={() => void start(item.suggestionId)}>{translate(language, "challengeChoose")}</button><button className="secondary" disabled={busy} onClick={() => setDismissed(true)}>{translate(language, "challengeNotNow")}</button></div></article>)}</div></section>;
}

function statusKey(status: ChallengePresentation["status"]): TranslationKey {
  return status === "completed" ? "challengeCompleted" : status === "failed" ? "challengeFailed" : status === "abandoned" ? "challengeAbandoned" : "challengeActive";
}

export function ChallengePanel({ challenge, language, active = false, compact = false, onChanged }: { challenge: ChallengePresentation; language: Language; active?: boolean; compact?: boolean; onChanged?: () => void }) {
  const [busy, setBusy] = useState(false);
  if (!isPresentableChallenge(challenge)) return null;
  const abandon = async () => {
    if (!window.confirm(translate(language, "challengeAbandonConfirm"))) return;
    setBusy(true);
    try { await api.abandonActiveChallenge(); onChanged?.(); } finally { setBusy(false); }
  };
  return <section className={`panel challenge-progress ${active ? "active" : "finished"}${compact ? " compact-goal" : ""}`}><div className="challenge-progress-head"><div><span className="eyebrow">{translate(language, statusKey(challenge.status))}</span><h2>{translate(language, typeKeys[challenge.challengeType])}</h2><p><strong>{vehicleDisplayName(challenge, language)}</strong> · {classLabel(challenge.vehicleClass, language)}</p></div><div className="challenge-score"><small>{translate(language, "challengeSuccesses")}: {challenge.successfulBattles}/{challenge.requiredSuccesses}</small></div></div><ProgressBar value={challenge.completedBattles} max={challenge.targetBattles} label={translate(language, "challengeProgress")}/><p>{condition(challenge, language)}</p>{!compact && challenge.challengeType === "effective_survival" && <p className="muted">{translate(language, "challengeSurvivalExplanation")}</p>}<small>{translate(language, "challengeOnlyVehicle")}</small>{active && !compact && <button className="secondary challenge-abandon" disabled={busy} onClick={() => void abandon()}>{translate(language, "challengeAbandon")}</button>}</section>;
}

function ChallengeHistoryItem({ challenge, language }: { challenge: ChallengePresentation; language: Language }) {
  if (!isPresentableChallenge(challenge)) return null;
  return <details className="challenge-history-item"><summary><div><strong>{vehicleDisplayName(challenge, language)}</strong><small>{classLabel(challenge.vehicleClass, language)} · {translate(language, typeKeys[challenge.challengeType])}</small><small>{translate(language, confidenceKeys[challenge.baselineConfidence])} · {translate(language, windowKeys[challenge.baselineWindow])}</small><small>{translate(language, "challengeStarted")}: {date(challenge.startedAt, language)}{challenge.finishedAt ? ` · ${translate(language, "challengeFinished")}: ${date(challenge.finishedAt, language)}` : ""}</small></div><span>{translate(language, statusKey(challenge.status))}</span><b>{challenge.completedBattles}/{challenge.targetBattles} · {challenge.successfulBattles}/{challenge.requiredSuccesses}</b></summary><div className="challenge-history-details"><p>{condition(challenge, language)}</p><small>{translate(language, "challengeFrozenNorm")}: {number(challenge.frozenBaselineValue, language)} · {translate(language, "eligibleBattles")}: {challenge.baselineEligibleBattles}</small><h4>{translate(language, "challengeCountedResults")}</h4>{challenge.battles.length ? <ol>{challenge.battles.map(battle => <li key={battle.ordinal}><b>#{battle.ordinal}</b><span>{number(battle.metricValue, language)}{battle.contributionValue !== null ? ` · ${translate(language, "challengeMinimumContribution")}: ${number(battle.contributionValue, language)}` : ""}</span><strong className={battle.success ? "success" : "muted"}>{translate(language, battle.success ? "challengeBattleSuccess" : "challengeBattleFailure")}</strong></li>)}</ol> : <p className="muted">{translate(language, "challengeNoSignal")}</p>}</div></details>;
}

export function ChallengeHistory({ language }: { language: Language }) {
  const [page, setPage] = useState<ChallengeHistoryPage>({ items: [], nextOffset: null });
  const [loading, setLoading] = useState(false);
  const load = async (append: boolean) => {
    setLoading(true);
    try {
      const next = await api.challengeHistory(append ? page.nextOffset ?? 0 : 0, PAGE_SIZE);
      setPage(current => ({ items: append ? [...current.items, ...next.items] : next.items, nextOffset: next.nextOffset }));
    } finally { setLoading(false); }
  };
  useEffect(() => { void load(false); }, []);
  return <section className="panel challenge-history">{page.items.map(item => <ChallengeHistoryItem key={item.id} challenge={item} language={language}/>)}{!page.items.length && !loading && <EmptyState icon="history" title={translate(language, "goalHistoryEmpty")} help={translate(language, "goalHistoryEmptyHelp")}/>} {loading && <div className="empty">{translate(language, "historyLoading")}</div>}{page.nextOffset !== null && <button className="secondary load-more" disabled={loading} onClick={() => void load(true)}>{translate(language, "loadMore")}</button>}</section>;
}
