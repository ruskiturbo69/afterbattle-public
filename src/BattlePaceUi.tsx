import { translate } from "./i18n";
import { battleCountLabel, battlePacePresentation } from "./presentation";
import type { BattlePaceRecord, BattlePaceSummary, Language } from "./types";

export function BattlePaceBadge({ pace, language }: { pace: BattlePaceRecord; language: Language }) {
  const presentation = battlePacePresentation(pace, language);
  if (!presentation.showBadge) return null;
  return <span className={`battle-pace-badge ${presentation.className}`}>
    <span aria-hidden="true">◆</span>{presentation.label}
  </span>;
}

export function BattlePaceDetails({ pace, language, durationSeconds = null }: { pace: BattlePaceRecord; language: Language; durationSeconds?: number | null }) {
  const presentation = battlePacePresentation(pace, language);
  const sizes = pace.initialTeam1Size !== null && pace.initialTeam2Size !== null
    ? `${pace.initialTeam1Size}v${pace.initialTeam2Size}`
    : "—";
  const score = pace.destroyedTeam1Score !== null && pace.destroyedTeam2Score !== null
    ? `${pace.destroyedTeam1Score}:${pace.destroyedTeam2Score}`
    : "—";
  return <section className="battle-pace-details" aria-label={translate(language, "paceContext")}>
    <div><span>{translate(language, "paceContext")}</span><strong>{presentation.label}</strong></div>
    {presentation.reason && <p>{presentation.reason}</p>}
    <dl>
      <div><dt>{translate(language, "paceDuration")}</dt><dd>{durationSeconds === null ? "—" : `${durationSeconds} s`}</dd></div>
      <div><dt>{translate(language, "paceTeams")}</dt><dd>{sizes}</dd></div>
      <div><dt>{translate(language, "paceDestroyedScore")}</dt><dd>{score}</dd></div>
    </dl>
  </section>;
}

export function BattlePaceSummaryPanel({ summary, language }: { summary: BattlePaceSummary; language: Language }) {
  const oneSided = summary.obviousSteamrolls + summary.borderlineSteamrolls;
  const coverage = `${translate(language, "paceCoverage")}: ${summary.classifiedBattles}/${summary.totalBattles}`;

  if (summary.totalBattles === 0) {
    return <section className="battle-pace-summary" aria-label={translate(language, "paceSummary")}>
      <div className="section-heading"><h3>{translate(language, "paceSummary")}</h3></div>
      <p>{translate(language, "paceNoBattles")}</p>
    </section>;
  }

  if (summary.classifiedBattles === 0) {
    return <section className="battle-pace-summary" aria-label={translate(language, "paceSummary")}>
      <div className="section-heading"><h3>{translate(language, "paceUnavailableTitle")}</h3><span>{coverage}</span></div>
      <p>{translate(language, "paceUnavailableDescription")}</p>
      <p>{translate(language, "paceUnavailableCount", { battles: battleCountLabel(summary.unknownBattles, language) })}</p>
    </section>;
  }

  const partialCoverage = summary.classifiedBattles < summary.totalBattles;
  const primaryCopy = partialCoverage
    ? translate(language, oneSided > 0 ? "pacePartialOneSided" : "pacePartialNone", {
        oneSided,
        classified: summary.classifiedBattles,
        obvious: summary.obviousSteamrolls,
        borderline: summary.borderlineSteamrolls,
      })
    : translate(language, oneSided > 0 ? "paceFullOneSided" : "paceFullNone", {
        oneSided,
        total: summary.totalBattles,
        obvious: summary.obviousSteamrolls,
        borderline: summary.borderlineSteamrolls,
      });

  return <section className="battle-pace-summary" aria-label={translate(language, "paceSummary")}>
    <div className="section-heading"><h3>{translate(language, "paceSummary")}</h3><span>{coverage}</span></div>
    <div className="pace-summary-counts">
      <span><small>{translate(language, "paceObviousCount")}</small><b>{summary.obviousSteamrolls}</b></span>
      <span><small>{translate(language, "paceBorderlineCount")}</small><b>{summary.borderlineSteamrolls}</b></span>
      <span><small>{translate(language, "paceStandardCount")}</small><b>{summary.standardBattles}</b></span>
      <span><small>{translate(language, "paceUnknownCount")}</small><b>{summary.unknownBattles}</b></span>
    </div>
    <p>{primaryCopy}</p>
    {partialCoverage && <p>{translate(language, "pacePartialCoverage", { classified: summary.classifiedBattles, total: summary.totalBattles })}</p>}
    <p>{translate(language, "paceNeutralDisclaimer")}</p>
  </section>;
}
