# Implementation plan & phase status

Updated 2026-12-03. Phase status reflects what was built and tested in this repository, not intent.

| Phase | Scope | Status |
|---|---|---|
| 0 | Research, licences, architecture, threat model | Done — competitor research fetched 2026-12-03; repo licences via GitHub API; see docs |
| 1 | Foundation: auth, tenants, roles, MFA, design system | Done & tested |
| 2 | Documents, editor, PDF, templates | Done & tested; custom-font PDF via Gotenberg not exercised |
| 3 | E-signatures & audit evidence | Done; verified end to end in a browser |
| 4 | Catalogue, quotes, CPQ | Done & tested |
| 5 | Contracts, approvals, collaboration | CLM & approvals done; **real-time co-editing not started** |
| 6 | Forms, workflows, deal rooms | Done & tested; workflow canvas is a step list |
| 7 | Reporting, payments, integrations | Reporting done; payments sandbox only; 5 of 16 connectors |
| 8 | AI gateway, migration centre, platform admin | Gateway + local provider + admin done; external LLM untested; PandaDoc migration fixture-tested |
| 9 | Security review, performance, browser testing, release | Threat model, backup drill, scale & concurrency runs, Playwright suite done; pen-test, axe audit, Docker run outstanding |

## Next 6 weeks (proposed)
1. **Week 1–2:** Yjs + Hocuspocus collaboration (presence, cursors, lock enforcement in the auth hook); inline suggestions.
2. **Week 2:** S3/R2 storage adapter; SMTP (Postmark/SES) provider; ClamAV sidecar.
3. **Week 3:** Live sandbox runs for Stripe and HubSpot; Salesforce + Google Drive connectors.
4. **Week 4:** Gotenberg rendering path with embedded fonts as default; PDF visual regression tests.
5. **Week 5:** React Flow workflow canvas; axe accessibility audit; Docker Compose CI job.
6. **Week 6:** External penetration test, DPIA, QTSP selection if QES is required by first customers.
