# Afterbattle 0.1.0-alpha.1 — private tester guide

## Scope

Afterbattle is a local, unofficial World of Tanks random-battle tracker for Windows 10/11 x64. This is an unsigned private alpha. It has no telemetry, account, cloud backend or automatic updater and is not affiliated with Wargaming or XVM.

## Install and SmartScreen

1. Verify the installer SHA-256 against `SHA256SUMS.txt`.
2. Run the current-user NSIS installer. Node.js, pnpm and Rust are not required.
3. If SmartScreen warns about an unrecognized app, choose **More info**, verify `Afterbattle`, then **Run anyway** only when the hash matches.
4. The installer adds a Start menu entry.

## First launch

- The guide explains privacy boundaries, tray behavior, tracker status and WN8 data.
- Approve the detected WoT root or select it manually. It must contain `WorldOfTanks.exe` and `replays`.
- Missing WN8 data never blocks replay tracking. Network access is used only for the controlled XVM expected-values update.
- The guide can be dismissed without configuring the tracker and reopened under **Settings → About**.

## First battle and sessions

Enable replay recording in WoT, leave Afterbattle running and play a random battle. The first replay starts a session automatically. `Partial` means only metadata is available; `Full` means a valid result block was parsed. `WN8 N/A` means the battle is not eligible or expected values are unavailable; it is not zero.

The dashboard contains only the current session. Completed sessions and their exact battles remain under **History → View report**. End a session manually or let inactivity end it.

## Tray and exit

Closing the window hides it to the tray. Use **Quit** in the tray menu to stop the tracker. A second launch focuses the existing window instead of starting another tracker.

## Offline behavior

Replay tracking and history work offline. With a valid local XVM cache, WN8 remains available. Without a cache, WN8 is N/A while replay import continues normally.

## Diagnostics and bug reports

Use **Settings → About → Copy diagnostics**, save the copied text as JSON, and send it with a privacy-checked screenshot and reproduction steps. The report contains versions, safe status codes, table counts and database checks only.

You may send the diagnostics JSON, a redacted screenshot and reproduction steps. Do not send replays, `python.log`, SQLite/WAL/SHM, AppData, XVM cache, nickname, account IDs, arenaUniqueID, tokens, API keys or Credential Manager data unless explicitly requested and knowingly approved.

## Backup, update and uninstall

Exit Afterbattle from the tray and copy `%APPDATA%\app.afterbattle.desktop` before testing an update. Installing a newer build over this one should preserve data because the identifier and app data directory remain stable. Uninstalling the program and manually deleting AppData are separate actions. Keep AppData if you want to retain history.

See [KNOWN_ISSUES.md](KNOWN_ISSUES.md) for current limitations.
