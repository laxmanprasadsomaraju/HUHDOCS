# Single sign-on and security policies

Settings → **Single sign-on** (owners/admins with the `settings` permission).

## OIDC (Microsoft Entra ID, Okta, Google Workspace, Auth0, Keycloak …)

1. Register a web application at the IdP. Redirect URI: shown in the settings panel
   (`https://<domain>/api/v1/auth/sso/oidc/callback`). Scopes: `openid email profile`.
2. Enter the issuer URL (e.g. `https://login.microsoftonline.com/<tenant>/v2.0`), client id and secret.
   Wigmore fetches `/.well-known/openid-configuration` when you save and refuses mismatched issuers.
3. Enter the email domains that belong to the organisation (a domain can be claimed by one organisation only).

Security checks (tested in `backend/tests/sso.rs`): PKCE S256, single-use `state` (10 min), `nonce`,
ID-token signature against the IdP's JWKS (RS256/384/512, PS256, ES256 only), `iss`, `aud`, `exp` (60 s leeway),
`email_verified=true`, email domain must be one of the configured domains, no open redirect (`return_to` must be a relative path).

## SAML 2.0

1. Download Wigmore's SP metadata from the URL in the settings panel, or enter manually:
   Entity ID = metadata URL, ACS (HTTP-POST) = `https://<domain>/api/v1/auth/sso/saml/acs/<org-id>`, NameID = email address.
2. Paste the IdP metadata XML. It **must contain the IdP signing certificate**; unsigned responses are never accepted.
3. Configure the IdP to sign the **assertion** (or response and assertion) with RSA-SHA256 or stronger. SHA-1 digests and signatures are refused.

Verification uses xmlsec through the `samael` crate (no custom XML-signature code). Tested: valid signed
assertion → session; tampered assertion, foreign key, unknown `InResponseTo`, wrong audience, replayed relay state → rejected.
Assertions must carry `SubjectConfirmationData/@NotOnOrAfter`.

## Provisioning and enforcement

* **Just-in-time provisioning** (default on): first sign-in creates the user and membership with the default role.
* **Require SSO**: password sign-in is refused for members whose email domain is configured. **Owners keep password + MFA** as break-glass so a broken IdP cannot lock the organisation out.
* SCIM provisioning/deprovisioning is **not** provided; remove users in Settings → Members (or disable them at the IdP, which blocks new SSO sessions).

## Security policy

| Setting | Effect |
|---|---|
| Require two-factor authentication | Password sessions without MFA can reach only MFA setup until it is enabled (SSO sessions are exempt: the IdP owns the factors) |
| Session length | 1–24 hours (default 12) for new sessions |
| IP allow-list | CIDR list (IPv4/IPv6) applied to sign-in, sessions and API keys; the API refuses a list that excludes the administrator's current address |

All changes are audited (`sso.configured`, `security.policy_updated`, `auth.sso_login`, `sso.login_failed`, `member.jit_provisioned`).
