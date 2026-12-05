# Progress ledger

One row per milestone checkpoint. "Tests" lists only suites actually run on that commit.

| Date (UTC) | Branch | Commit | Completed | Tests on this commit | Remaining |
|---|---|---|---|---|---|
| 2026-12-05 20:35 | main | ece1adc | Git baseline. No earlier repository, bundle or reflog existed; lost 2026-12-03 work (collab server, report builder upgrades, migration rewrite, MCP 0.2.0, compose rewrite) is unrecoverable from this environment and is being rebuilt. | — | Milestones 0–10 |
| 2026-12-05 20:46 | phase2-recovery | (this commit) | M0 baseline: all suites on one revision; fixed Vitest config and a hydration-race flake | Rust 312, Vitest 42, Playwright 43, MCP 17 = 414 | M1–M10 |
