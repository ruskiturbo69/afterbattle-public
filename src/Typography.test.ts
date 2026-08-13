import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import mediumFont from "./assets/fonts/BarlowCondensed-Medium.woff2?url";
import semiboldFont from "./assets/fonts/BarlowCondensed-SemiBold.woff2?url";
import boldFont from "./assets/fonts/BarlowCondensed-Bold.woff2?url";
import { translate } from "./i18n";

const alphaCss = readFileSync("src/alpha.css", "utf8");
const stylesCss = readFileSync("src/styles.css", "utf8");
const license = readFileSync("src/assets/fonts/OFL.txt", "utf8");
const allCss = `${stylesCss}\n${alphaCss}`;
const cssRules = [...alphaCss.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selectors, declarations]) => ({ selectors, declarations }));

function hasRole(selector: string, role: "display" | "body" | "ui" | "numeric") {
  return cssRules.some(rule =>
    rule.selectors.split(",").some(candidate => candidate.trim().endsWith(selector))
    && new RegExp(`font-family:\\s*var\\(--font-${role}\\)`).test(rule.declarations),
  );
}

describe("Afterbattle typography contract", () => {
  it("bundles exactly the three local display weights with swap", () => {
    expect([mediumFont, semiboldFont, boldFont]).toHaveLength(3);
    expect([mediumFont, semiboldFont, boldFont]).toEqual(
      expect.arrayContaining([
        expect.stringContaining("BarlowCondensed-Medium"),
        expect.stringContaining("BarlowCondensed-SemiBold"),
        expect.stringContaining("BarlowCondensed-Bold"),
      ]),
    );
    expect(alphaCss.match(/@font-face/g)).toHaveLength(3);
    expect(alphaCss.match(/font-display:\s*swap/g)).toHaveLength(3);
    expect(alphaCss).toMatch(/font-weight:\s*500/);
    expect(alphaCss).toMatch(/font-weight:\s*600/);
    expect(alphaCss).toMatch(/font-weight:\s*700/);
  });

  it("has no external font request and includes the OFL license", () => {
    expect(allCss).not.toMatch(/https?:\/\//);
    expect(allCss).not.toContain("fonts.googleapis.com");
    expect(allCss).not.toContain("fonts.gstatic.com");
    expect(license).toContain("SIL OPEN FONT LICENSE Version 1.1");
    expect(license).toContain("Copyright 2017 The Barlow Project Authors");
  });

  it("defines centralized display, body, UI, numeric and rhythm tokens", () => {
    expect(alphaCss).toMatch(/--font-display:\s*"Afterbattle Display",\s*"Bahnschrift",\s*"Segoe UI Variable Display",\s*"Segoe UI",\s*sans-serif/);
    expect(alphaCss).toMatch(/--font-body:\s*"Segoe UI Variable Text",\s*"Segoe UI",\s*sans-serif/);
    expect(alphaCss).toMatch(/--font-ui:\s*"Segoe UI Variable Text",\s*"Segoe UI",\s*sans-serif/);
    expect(alphaCss).toMatch(/--font-numeric:\s*"Afterbattle Display",\s*"Bahnschrift",\s*"Segoe UI Variable Display",\s*"Segoe UI",\s*sans-serif/);
    for (const token of ["weight-regular", "weight-medium", "weight-semibold", "weight-bold", "line-display", "line-heading", "line-body", "line-compact", "tracking-display", "tracking-heading", "tracking-label", "tracking-uppercase"]) {
      expect(alphaCss).toContain(`--${token}:`);
    }
  });

  it("keeps display on the brand, page titles, report titles and short performance headings", () => {
    expect(hasRole(".brand strong", "display")).toBe(true);
    expect(hasRole(".page-header h1", "display")).toBe(true);
    expect(hasRole(".page-head h1", "display")).toBe(true);
    expect(hasRole(".report-title", "display")).toBe(true);
    expect(hasRole(".vehicle-report-title", "display")).toBe(true);
    expect(hasRole(".trend-panel-head h2", "display")).toBe(true);
    expect(hasRole(".trend-signal-card h3", "display")).toBe(true);
    expect(alphaCss).not.toMatch(/h1,\s*h2,\s*h3,\s*h4[\s\S]{0,120}font-family:\s*var\(--font-display\)/);
  });

  it("keeps section, ordinary card and empty-state titles on the body role", () => {
    expect(hasRole(".section-heading h2", "body")).toBe(true);
    expect(hasRole(".challenge-card h3", "body")).toBe(true);
    expect(hasRole(".empty-state strong", "body")).toBe(true);
    expect(hasRole(".goal-empty-content h2", "body")).toBe(true);
    expect(hasRole(".challenge-empty h2", "body")).toBe(true);
    expect(hasRole(".session-battle-surface .section-heading h2", "body")).toBe(true);
    expect(hasRole(".battle-pace-summary .section-heading h3", "body")).toBe(true);
    expect(hasRole(".section-heading h2", "display")).toBe(false);
    expect(hasRole(".challenge-empty h2", "display")).toBe(false);
  });

  it("keeps vehicle names and session dates on the body role", () => {
    expect(hasRole(".battle-identity strong", "body")).toBe(true);
    expect(hasRole(".vehicle-card strong", "body")).toBe(true);
    expect(hasRole(".session-identity > strong", "body")).toBe(true);
    expect(hasRole(".vehicle-report-head > span b", "body")).toBe(true);
    expect(hasRole(".session-identity > strong", "numeric")).toBe(false);
  });

  it("keeps body, sidebar, buttons, filters and form controls on readable roles", () => {
    expect(alphaCss).toMatch(/body\s*\{[^}]*font-family:\s*var\(--font-body\)/);
    expect(hasRole(".shell aside nav", "ui")).toBe(true);
    expect(hasRole(".history-filters", "ui")).toBe(true);
    expect(hasRole("button", "ui")).toBe(true);
    expect(hasRole("input", "ui")).toBe(true);
    expect(hasRole("select", "ui")).toBe(true);
  });

  it("keeps metric, history, challenge and pace values on the numeric role", () => {
    expect(hasRole(".metric-card > strong", "numeric")).toBe(true);
    expect(hasRole(".history-summary-rail b", "numeric")).toBe(true);
    expect(hasRole(".history-coverage b", "numeric")).toBe(true);
    expect(hasRole(".challenge-history-item summary > b", "numeric")).toBe(true);
    expect(hasRole(".pace-summary-counts b", "numeric")).toBe(true);
    expect(hasRole(".battle-pace-details dd", "numeric")).toBe(true);
    expect(alphaCss).toContain("font-variant-numeric: tabular-nums");
    expect(alphaCss).toContain('font-feature-settings: "tnum" 1');
    expect(alphaCss).toMatch(/font-feature-settings:\s*"tnum" 1;[\s\S]{0,120}letter-spacing:\s*normal/);
  });

  it("preserves Polish and English presentation strings", () => {
    expect(translate("pl", "survival")).toBe("Przeżywalność");
    expect(translate("pl", "settings")).toBe("Ustawienia");
    expect(translate("pl", "battleResultWin")).toBe("Zwycięstwo");
    expect(translate("pl", "paceBorderline")).toBe("Możliwy steamroll");
    expect(translate("pl", "weakestTrend")).toBe("Najsłabszy trend");
    expect(translate("en", "survival")).toBe("Survival");
    expect(translate("en", "settings")).toBe("Settings");
    expect(translate("en", "paceContext")).toBe("Battle pace context");
  });
});
