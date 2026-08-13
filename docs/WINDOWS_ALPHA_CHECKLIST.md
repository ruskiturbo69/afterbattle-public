# Windows alpha acceptance checklist

Run this checklist on a physical Windows 10 x64 machine and a physical Windows 11 x64 machine before calling the alpha accepted.

- Install with the current-user NSIS package; confirm no administrator prompt and no autostart entry.
- Approve a real WoT EU root; confirm only its display name appears in UI and the full path is absent from SQLite/export.
- Play 2–3 random battles and compare the second replay block, result screen, SQLite row, and existing UI values.
- Confirm completed two-block replays become Full and a one-block replay upgrades in place after WoT appends results.
- Play two rapid battles in the same vehicle; confirm no stats are swapped.
- Rotate/truncate `python.log` by restarting the client; confirm no old delta is replayed.
- Hide the app to tray, play a battle, and confirm the session updates. Verify Open, Pause/Resume, End session, and Quit.
- Leave a session inactive for its configured timeout while hidden; confirm one final report and a new session after the next battle.
- Confirm Full replay results do not require `sessionStats`; an absent result block remains Partial/N/A without negative feedback or fake zeroes.
- Import history; confirm no more than 500 replays/90 days and no active session is created.
- Export a session and inspect it for account ID, fingerprint/arena ID, session UUID, exact time, full path, and raw content.
- Configure then delete Tomato/WG credentials and all data; confirm Credential Manager entries and SQLite rows are gone.
- Repeat the same replay scan; confirm 100% deduplication.

Record WoT build, Afterbattle commit, OS build, battle count, correlated count, partial count, ambiguous count, and every deviation.
