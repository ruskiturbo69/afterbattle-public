# Security policy

Security and user control are release-blocking requirements for Afterbattle.

## Reporting a vulnerability

Do not open a public issue for a suspected vulnerability. Use the repository's private GitHub Security Advisory reporting flow. Include the affected version, reproduction steps, impact, and any suggested mitigation. Do not include real Tomato.gg keys or private player data.

Until a public repository and private advisory channel are configured, do not distribute the application outside the local alpha.

## Supported versions

Only the newest published beta will receive security fixes. The project is currently an unreleased local alpha.

## Security invariants

- The frontend has no external network access.
- Rust network requests use a compiled-in HTTPS base URL and disable redirects.
- The approved WoT path and optional Tomato/Wargaming credentials are stored only in Windows Credential Manager.
- Paths, credentials, profile/account identifiers, and raw inputs are never stored in SQLite, exports, logs, environment files, or crash reports.
- Replay, log, and API inputs are untrusted: canonicalized where applicable, hard-size-limited, parsed, normalized, and stored with parameterized SQL.
- Missing or ambiguous metrics remain NULL/N/A and cannot produce categorical coaching.
- Optional network bodies are streamed through hard limits; redirects are disabled and destinations are compiled in.
- The application does not request administrator privileges.
- No remote scripts, fonts, images, or frames are loaded.
- Telemetry and automated crash uploads are absent.
- Pseudonymized exports omit nickname, account ID, fingerprints/arena IDs, exact timestamps, paths, UUIDs, and credentials.
- Deletion stops the tracker, removes every Credential Manager entry, transactionally deletes history while preserving language/timeout preferences, truncates WAL, and vacuums the database.

## Release requirements

Public releases require:

1. Passing Rust, TypeScript, UI, and migration tests.
2. `cargo audit` and `pnpm audit` with no unaccepted high-severity findings.
3. A generated software bill of materials and SHA-256 checksums.
4. A protected release workflow with human approval.
5. A Tauri updater signature whose private key is kept outside the repository.
6. A Windows Authenticode signature from a protected code-signing identity.
7. Review of all changes to IPC commands, network destinations, credentials, persistence, exports, and the updater.
8. Verification that source maps and secrets are absent from the release artifact.

Updater signing and Authenticode signing are independent controls; both are required for a public beta.

## Dependency policy

Dependencies are pinned through `pnpm-lock.yaml` and `Cargo.lock`. New dependencies need a concrete justification, license review, and source/reputation review. Runtime plugins are avoided unless their capability is required. Automated dependency updates must pass the full test and audit suite.
