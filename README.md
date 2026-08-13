# Afterbattle

Afterbattle is a local-first Windows desktop analytics application for World of Tanks, built to turn raw replay data into deterministic, privacy-conscious performance insights.

| | |
|---|---|
| Status | Alpha 0.2, actively developed |
| Platform | Windows desktop (10/11) |
| Architecture | Tauri 2 + Rust + React/TypeScript |
| Storage | Local SQLite (schema v9) |
| Development | AI-assisted engineering workflow |
| License | Apache-2.0 |

Afterbattle is not affiliated with, endorsed by, or sponsored by Wargaming, World of Tanks, Tomato.gg, or XVM.

## Why this project exists

World of Tanks exposes a lot of post-battle data, but raw counters do not answer questions such as:

- How is my recent form changing?
- Which vehicles and sessions are consistently strong or weak?
- Where are opportunities being lost?
- Which conclusions are supported by complete data, and which should remain N/A?
- How can feedback stay useful without inventing causes from incomplete evidence?

Afterbattle treats those questions as a data-contract and product-engineering problem: parse only the supported local evidence, preserve missing values as missing, and make analytics deterministic and inspectable.

## Key features

- Local replay parsing and tracking with bounded input handling, partial-to-full upgrades, and deduplication.
- Local SQLite persistence with automatic sessions, history for sessions/battles/vehicles, and read-only reports.
- Deterministic WN8, personal and per-vehicle baselines, trends, and session insights with explicit N/A semantics.
- Versioned, fail-closed contracts that preserve nullable raw facts instead of inventing zero values.
- Battle Pace Context, persistent vehicle challenges, and Attempts & Conversion v2 with metric-specific coverage.
- Tauri 2 + Rust + React/TypeScript desktop architecture with Polish/English UI, tray operation, and offline-first behavior.
- Automated tests, Windows CI, controlled runtime audits, and manual acceptance around real boundary cases.

Optional integrations can extend the local application, but the core tracker works without a cloud backend or user account.

The team-relative results engine is currently an internal, read-only analytics module. It is not exposed as a public API or UI feature yet.

## Attempts & Conversion

Attempts & Conversion is a concrete example of the project’s contract-first approach. The v2 contract keeps coverage metric-specific instead of treating every counter as one global funnel:

- common context eligibility is separate from hit-rate eligibility;
- hit rate uses `shots → direct enemy hits`;
- penetration rate uses `direct enemy hits → piercing enemy hits`;
- direct team hits, explosion hits, and damage are retained as separate facts;
- `null` is not zero, and a zero denominator is not a rejection;
- invalid or conflicting facts fail closed with stable reason catalogs;
- Rust engine output is mapped through a stable DTO and validated again at the TypeScript boundary before rendering.

This keeps partial evidence visible without turning it into a misleading score.

## Architecture

```text
World of Tanks replay
        ↓
Bounded local tracker and replay parser
        ↓
Normalized Battle + versioned anonymous facts
        ↓
SQLite v9 persistence
        ↓
Deterministic analytics engines
        ↓
Rust/Tauri commands
        ↓
TypeScript runtime validation
        ↓
React UI
```

The Rust backend owns path validation, file handles, parsing, credential access, SQLite, and analytics rules. The WebView receives typed IPC responses and has no direct filesystem, credential, or arbitrary network capability. Optional expected-value updates and integrations are controlled by the backend.

## Engineering decisions

- Fail-closed versioned contracts for parser, feature, facts, DTO, and UI boundaries.
- Nullable raw facts instead of false zero values.
- Separate domain concerns across parsing, persistence, analytics, and presentation.
- Read-only deterministic analytics engines with checked arithmetic and stable ordering.
- Explicit parser provenance and idempotent reprocessing.
- Transactional, additive migrations with integrity and foreign-key checks.
- Local-first privacy model with bounded file access and no telemetry.
- Test-first boundary validation followed by controlled manual acceptance on Windows.

## Engineering case study

### Problem

The first Attempts & Conversion model treated counter availability too globally. A missing counter could incorrectly exclude a different metric that was still calculable.

### Discovery

An end-to-end audit showed that hit rate and penetration rate have different required inputs and must not share one denominator or rejection decision.

### Correction

The v2 implementation separated common context, hit-rate eligibility, penetration-rate eligibility, and independent fact coverage. It aggregates checked sums before division and preserves `null` values.

### Validation

Regression tests cover missing piercing without blocking hit rate, missing shots without blocking penetration rate, valid zero values, zero denominators, conflict reasons, DTO invariants, and TypeScript validation.

### Outcome

The contract is explicit, deterministic, fail-closed, and testable at the Rust engine, JSON DTO, and UI boundaries.

## AI-assisted development

Afterbattle is developed through an AI-assisted engineering workflow. Coding agents are used for scoped implementation, refactoring, test generation, code review, and validation. Requirements and contracts are written before implementation, and agent output is checked through automated tests, security audits, controlled real-data copies, and manual acceptance.

The working process is intentionally explicit:

```text
specification → implementation → tests → runtime validation
→ audit → narrow correction → re-audit → checkpoint
```

AI output is not treated as a source of truth; the repository’s contracts, tests, and observed behavior are the authority.

One concrete example is the Attempts & Conversion pipeline: coding agents were used across multiple narrowly scoped implementation passes, while the frozen contract, regression tests, runtime audits, and acceptance criteria remained the source of truth.

## Why this is interesting as an AI engineering project

Afterbattle is intentionally built around an AI-assisted engineering workflow rather than one-off code generation. Development moves from explicit contracts to scoped implementation, automated regression testing, runtime audits, narrow corrections, and human acceptance. This makes the repository a practical example of using coding agents in a real software project while keeping correctness and system behavior independently verifiable.

## Quality and validation

The current checkpoint has been validated locally on Windows:

- Frontend tests: 168/168 passed.
- Rust tests: 367 passed, 0 failed.
- Existing destructive manual cleanup tests: 2 ignored by design.
- Frontend production build: PASS.
- `cargo fmt --check`: PASS.
- `cargo clippy --all-targets -- -D warnings`: PASS.
- `git diff --check`: PASS.

GitHub Actions CI is configured for Windows and runs frontend tests/build plus Rust formatting, Clippy, and tests. This repository does not claim a release or production-readiness guarantee.

## Project status and limitations

Alpha 0.2 is a working local analytics product under active development. The current scope is Windows desktop usage with locally recorded random-battle replays.

Known limitations include:

- Replay formats are version-gated; unsupported or ambiguous shapes remain partial or Unknown.
- Attempts & Conversion deliberately excludes SPG mechanics and does not infer missing counters or causes.
- Optional XVM expected-value updates require a validated dataset; offline operation uses the local snapshot when available.
- Tomato.gg and Wargaming integrations are optional and not required by the core local tracker.
- No installer or public release artifact is included in this repository.
- Native Tauri behavior at every Windows scaling and display configuration remains part of the release checklist.

## Running locally

Prerequisites:

- Windows 10 or 11.
- Node.js 20 or newer.
- pnpm 11.
- Rust 1.88 or newer.
- Microsoft C++ Build Tools and WebView2 for Tauri development.

```powershell
pnpm install --frozen-lockfile
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
pnpm tauri dev
```

The application asks the user to approve a local World of Tanks installation before tracking replays. Core replay parsing, SQLite persistence, and analytics run locally. A release build is not provided by this portfolio repository.

## Privacy and security

Afterbattle is local-first:

- replay and `python.log` processing happens locally;
- raw replay contents are not sent to the frontend or stored in battle tables;
- SQLite history is local and uses nullable, versioned facts;
- credentials are kept in Windows Credential Manager;
- there is no telemetry, advertising, cloud AI, or developer backend;
- network access is restricted to the fixed validated expected-value source and integrations explicitly configured by the user.

The application validates approved paths, bounds untrusted files, uses a narrow Tauri capability set, and keeps unsupported or conflicting data out of deterministic analytics.

## Repository structure

```text
src/                    React/TypeScript UI, contracts, tests, and local assets
src-tauri/src/           Rust backend, parser, SQLite storage, and analytics engines
src-tauri/capabilities/  Tauri permission declarations
docs/                    Architecture, privacy, threat model, checklists, and research
.github/workflows/       Windows CI
```

## Screenshots

No screenshots are bundled in this repository. This avoids publishing local account names, replay metadata, or other user-specific data.

## License

The project is licensed under Apache-2.0. See [LICENSE](LICENSE). The bundled Barlow Condensed font files have their own SIL Open Font License notice in [src/assets/fonts/OFL.txt](src/assets/fonts/OFL.txt).

World of Tanks and related marks belong to their respective owners. Afterbattle is an independent project and is not affiliated with Wargaming.
