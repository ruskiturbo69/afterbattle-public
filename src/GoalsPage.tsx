import { ChallengeHistory, ChallengePanel } from "./ChallengeUi";
import { translate } from "./i18n";
import type { AppSnapshot, Language } from "./types";
import { MetricIcon, PageHeader, SurfaceCard } from "./Ui";

export function GoalsPage({ snapshot, language, onChanged, onOpenHistory }: { snapshot: AppSnapshot; language: Language; onChanged: () => void; onOpenHistory: () => void }) {
  return <div className="goals-page"><PageHeader eyebrow={translate(language, "currentForm")} title={translate(language, "goals")} description={translate(language, "goalsSubtitle")}/>
    <div className="goals-primary">{snapshot.activeChallenge ? <ChallengePanel challenge={snapshot.activeChallenge} language={language} active onChanged={onChanged}/> : <SurfaceCard variant="empty" className="goal-empty-card"><div className="goal-empty-content"><MetricIcon name="goal" tone="action"/><div><h2>{translate(language, "noActiveGoal")}</h2><p>{translate(language, "goalEmptyExplanation")}</p><small>{translate(language, "goalEmptyRequirements")}</small></div><button className="secondary" onClick={onOpenHistory}>{translate(language, "historySessions")}</button></div></SurfaceCard>}
      {snapshot.latestFinishedChallenge ? <div className="last-goal-column"><div className="section-heading"><h2>{translate(language, "lastGoal")}</h2></div><ChallengePanel challenge={snapshot.latestFinishedChallenge} language={language}/></div> : <SurfaceCard variant="raised" className="goals-how"><div className="section-heading"><h2>{translate(language, "howGoalsWork")}</h2></div><ol><li><span>1</span><p>{translate(language, "goalHowSession")}</p></li><li><span>2</span><p>{translate(language, "goalHowBaseline")}</p></li><li><span>3</span><p>{translate(language, "goalHowChoose")}</p></li></ol></SurfaceCard>}
    </div>
    <div className="section-heading goal-history-heading"><h2>{translate(language, "goalHistory")}</h2></div><ChallengeHistory language={language}/>
  </div>;
}
