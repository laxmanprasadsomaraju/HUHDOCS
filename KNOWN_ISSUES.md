# Known issues (checked 23 December 2026, macOS)

## Test results
- Frontend: type check, 87/87 unit tests and production build passed. Playwright end-to-end tests were not run.
- Backend: last complete run was 499 passed, 4 failed, and the SSO test binary crashed (SIGSEGV). Not re-run to completion after that.
  - `pdf_fields::placement_accuracy_across_page_sizes_and_rotations` and `quick_sign::library_templates_send_sign_and_download`: `pdftotext` (poppler) was not installed.
  - `api_signing::sequential_signing_full_flow`: document stayed `partially_signed`, expected `completed`. Cause not investigated.
  - `scenarios::scenario_e_tenant_isolation`: unwrap on a missing value (tests/scenarios.rs:116). Cause not investigated; check tenant isolation before real use.
  - `tests/sso.rs`: invalid memory reference. Cause not investigated.

## Build requirements on macOS
`brew install libxmlsec1 poppler`

## Branches
- `main` / `phase4`: latest code, including Quick Sign.
- `local-signing-extras`: signature pad, guided fill, extra field kinds and masks. Based on an older commit, not merged, not tested. Its migration 0010 clashes in number with `0010_billing.sql` on main.

## Not verified
Docker Compose has not been run on a real host. See HANDOVER.md for the rest.
