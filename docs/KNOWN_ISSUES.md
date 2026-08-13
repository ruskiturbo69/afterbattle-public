# Known issues — 0.1.0-alpha.1

- Unsigned private alpha; Windows SmartScreen may warn on install or launch.
- Windows 10/11 x64 only; no macOS, Linux or ARM support in this package.
- No automatic application updates. Updates are installed manually.
- Old, one-block or incomplete replays may remain Partial and show WN8 N/A.
- Very old replay formats are not guaranteed to parse.
- The planned richer baseline/anomaly, steamroll and opportunity/conversion analysis is not implemented. Existing feedback is limited and deterministic.
- Technical replay metadata does not provide a complete official Polish display-name catalogue for every map or vehicle; safe cleaned identifiers or “unknown” may be shown.
- Network loss or unavailable XVM data disables WN8 until a valid local snapshot exists, but does not block replay tracking.
- Diagnostics are copied to the clipboard rather than saved through a file dialog to avoid adding broad filesystem capabilities.
- The installer has not yet been verified on a second physical computer. This candidate requires a controlled installation test before it is shared.
