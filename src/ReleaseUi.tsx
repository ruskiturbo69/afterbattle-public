import { Component, type ErrorInfo, type ReactNode, useEffect, useState } from "react";

import { api } from "./api";
import { translate } from "./i18n";
import { APP_NAME, APP_VERSION, RELEASE_CHANNEL } from "./release";
import type { AppSnapshot, Language } from "./types";
import { BrandMark } from "./Ui";

async function copyDiagnostics(language: Language): Promise<boolean> {
  try {
    const report = await api.diagnostics(language);
    await navigator.clipboard.writeText(report);
    return true;
  } catch {
    return false;
  }
}

export function FirstRunGuide({ snapshot, language, onLanguage, onDone }: { snapshot: AppSnapshot; language: Language; onLanguage: (language: Language) => void; onDone: (snapshot: AppSnapshot) => void }) {
  const [path, setPath] = useState("");
  const [detected, setDetected] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => { void api.detectInstallations().then(paths => { setDetected(paths); if (paths[0]) setPath(paths[0]); }).catch(() => {}); }, []);
  const finish = async (configure: boolean) => {
    setBusy(true);
    setError("");
    try {
      if (configure && !snapshot.configured) {
        await api.configureLocal(path, language);
        await api.importLocalHistory();
      }
      await api.completeOnboarding();
      onDone(await api.snapshot());
    } catch {
      setError(translate(language, "requiresConfiguration"));
    } finally {
      setBusy(false);
    }
  };
  const ready = snapshot.configured && snapshot.sourceStatus.configured;
  const expected = snapshot.wn8Presentation.expectedValues.availability === "available";
  const checks = ["onboardingLocal", "onboardingReplays", "onboardingTray", "onboardingNavigation"] as const;
  return <div className="modal-backdrop onboarding-layer"><section className="modal first-run" role="dialog" aria-modal="true" aria-labelledby="first-run-title">
    <header className="first-run-head"><BrandMark/><div><span className="eyebrow">{RELEASE_CHANNEL}</span><h2 id="first-run-title">{translate(language, "onboardingTitle")}</h2><p>{translate(language, "onboardingIntro")}</p></div><div className="lang"><button className={language === "pl" ? "active" : ""} onClick={() => onLanguage("pl")}>PL</button><button className={language === "en" ? "active" : ""} onClick={() => onLanguage("en")}>EN</button></div></header>
    <div className="onboarding-checklist">{checks.map(key => <p key={key}><span className="check-mark" aria-hidden="true"/>{translate(language, key)}</p>)}</div>
    <div className="onboarding-status"><div><span>{translate(language, "replayFolderStatus")}</span><strong className={ready ? "success" : "warning-text"}>{translate(language, ready ? "readyStatus" : "requiresConfiguration")}</strong>{snapshot.sourceStatus.clientVersion && <small>{snapshot.sourceStatus.clientVersion}</small>}</div><div><span>{translate(language, "trackerStatus")}</span><strong>{snapshot.sourceStatus.active ? translate(language, "readyStatus") : translate(language, "requiresConfiguration")}</strong></div><div><span>{translate(language, "wn8Data")}</span><strong>{translate(language, expected ? "wn8Available" : "wn8Unavailable")}</strong><small>{translate(language, "wn8Optional")}</small></div></div>
    {!ready && <><label>{translate(language, "path")}<input value={path} onChange={event => setPath(event.target.value)} placeholder="C:\\Games\\World_of_Tanks_EU"/></label>{detected.map(item => <button key={item} className="detected" onClick={() => setPath(item)}>{translate(language, "detect")}</button>)}</>}
    {error && <p className="error">{error}</p>}
    <div className="onboarding-actions">{!ready && <button className="secondary" disabled={busy} onClick={() => void finish(false)}>{translate(language, "skipForNow")}</button>}<button className="primary" disabled={busy || (!ready && !path.trim())} onClick={() => void finish(!ready)}>{translate(language, ready ? "finishOnboarding" : "configureAndContinue")}</button></div>
  </section></div>;
}

export function AboutPanel({ snapshot, language, onReopen }: { snapshot: AppSnapshot; language: Language; onReopen: () => void }) {
  const [message, setMessage] = useState("");
  const expected = snapshot.wn8Presentation.expectedValues;
  const copy = async () => setMessage(translate(language, await copyDiagnostics(language) ? "diagnosticsCopied" : "diagnosticsFailed"));
  return <section className="panel about-panel"><h2>{translate(language, "about")}</h2><div className="about-grid"><div><span>{APP_NAME}</span><strong>{translate(language, "version")} {APP_VERSION}</strong><small>{translate(language, "releaseChannel")}: {RELEASE_CHANNEL}</small></div><div><span>{translate(language, "trackerStatus")}</span><strong>{snapshot.sourceStatus.active ? translate(language, "readyStatus") : translate(language, "requiresConfiguration")}</strong><small>{translate(language, "replayFolderStatus")}: {snapshot.configured ? translate(language, "readyStatus") : translate(language, "requiresConfiguration")}</small></div><div><span>{translate(language, "wn8Data")}</span><strong>{translate(language, expected.availability === "available" ? "wn8Available" : "wn8Unavailable")}</strong>{expected.sourceVersion && <small>XVM · {expected.sourceVersion}</small>}</div></div><p>{translate(language, "noTelemetry")}</p><p>{translate(language, "xvmAttribution")}</p><p>{translate(language, "unofficial")}</p><div className="actions left"><button className="secondary" onClick={onReopen}>{translate(language, "reopenOnboarding")}</button><button className="secondary" onClick={() => void copy()}>{translate(language, "copyDiagnostics")}</button></div>{message && <p className={message === translate(language, "diagnosticsCopied") ? "success" : "error"}>{message}</p>}</section>;
}

export function FriendlyFailure({ language }: { language: Language }) {
  const [message, setMessage] = useState("");
  const copy = async () => setMessage(translate(language, await copyDiagnostics(language) ? "diagnosticsCopied" : "diagnosticsFailed"));
  return <main className="friendly-failure"><BrandMark decorative={false}/><h1>{translate(language, "uiLoadFailed")}</h1><p>{translate(language, "uiLoadHelp")}</p><div className="actions"><button className="primary" onClick={() => location.reload()}>{translate(language, "restartApp")}</button><button className="secondary" onClick={() => void copy()}>{translate(language, "copyDiagnostics")}</button></div>{message && <p>{message}</p>}</main>;
}

type BoundaryState = { failed: boolean };
export class AppErrorBoundary extends Component<{ children: ReactNode }, BoundaryState> {
  state: BoundaryState = { failed: false };
  static getDerivedStateFromError(): BoundaryState { return { failed: true }; }
  componentDidCatch(_error: Error, _info: ErrorInfo) { /* Intentionally no raw error logging. */ }
  render() {
    if (this.state.failed) {
      const language: Language = localStorage.getItem("afterbattle-language") === "en" ? "en" : "pl";
      return <FriendlyFailure language={language}/>;
    }
    return this.props.children;
  }
}
