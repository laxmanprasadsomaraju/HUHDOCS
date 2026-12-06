# Progress ledger

One row per milestone checkpoint. "Tests" lists only suites actually run on that commit.

| Date (UTC) | Branch | Commit | Completed | Tests on this commit | Remaining |
|---|---|---|---|---|---|
| 2026-12-05 20:35 | main | ece1adc | Git baseline. No earlier repository, bundle or reflog existed; lost 2026-12-03 work (collab server, report builder upgrades, migration rewrite, MCP 0.2.0, compose rewrite) is unrecoverable from this environment and is being rebuilt. | — | Milestones 0–10 |
| 2026-12-05 20:46 | phase2-recovery | (this commit) | M0 baseline: all suites on one revision; fixed Vitest config and a hydration-race flake | Rust 312, Vitest 42, Playwright 43, MCP 17 = 414 | M1–M10 |
| 2026-12-05 21:10 | phase2-recovery | bfde1c5 / 3a89b16 | M1 editor, M2 Gotenberg PDF pipeline | editor E2E 9, Vitest 57, PDF check 15/15 | — |
| 2026-12-05 23:00 | phase2-recovery | 3b2947b / 5a954fe | M3 collaboration server + editor integration | collab 12/12, collab E2E 2/2 | — |
| 2026-12-06 00:30 | phase2-recovery | eff9d4b | M4 interactive quote selection, durable finalize | quote-selection E2E 1/1, golden 130 | — |
| 2026-12-06 13:10 | phase2-recovery | adcfe44 / ee868c3 | Environment reset recovery: M5–M8 code restored and committed | untested at commit | tests |
| 2026-12-06 14:40 | phase2-recovery | cb39622 | M5–M10: email, reports/dashboards, workflow designer, migration centre, MCP 0.2.0 (stdio+HTTP+agent E2E), admin economics, axe, Next 16.5.0, performance, release assessment | Rust 373, Vitest 57, Playwright 69, collab 12, MCP 22+6+agent, PDF 15/15 = 540 | see RELEASE_ASSESSMENT.md blockers |
