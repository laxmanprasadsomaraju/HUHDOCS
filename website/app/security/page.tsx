import Link from "next/link";
import { CtaBand, PageHero, SectionHead } from "@/components/Blocks";
import { Shot } from "@/components/Shot";
import { meta } from "@/lib/meta";
import { SECURITY_EMAIL, SECURITY_EMAIL_IS_PLACEHOLDER } from "@/lib/site";

export const metadata = meta("/security/", "Security & trust", "The security controls implemented and tested in Wigmore Doc — encryption of integration credentials, argon2id passwords, TOTP MFA, SSO, hash-chained audit trail, encrypted backups, tenant isolation tests — and what we do not have yet.");

type Control = { area: string; items: { t: string; d: string }[] };
const CONTROLS: Control[] = [
  { area: "Accounts and access", items: [
    { t: "Password hashing with argon2id", d: "Passwords are hashed with argon2id, with lockout after repeated failures." },
    { t: "Multi-factor authentication (TOTP)", d: "Authenticator-app MFA for every user; organisations can require it." },
    { t: "Single sign-on: OIDC and SAML 2.0", d: "OIDC with PKCE, nonce and signature checks; SAML 2.0 with signed assertions, audience and time checks and replay protection. Tested against local identity-provider fixtures; verification with Entra ID, Okta and Google is in progress." },
    { t: "Organisation security policy", d: "IP allow-list, required MFA and session length, set by the organisation owner." },
    { t: "Sessions and API keys", d: "HttpOnly session cookies with CSRF protection and revocation on logout. API keys are stored hashed and scoped by role." },
  ] },
  { area: "Data protection", items: [
    { t: "Integration credentials encrypted with AES-256-GCM", d: "OAuth tokens and provider secrets are encrypted at rest and never returned by the API." },
    { t: "Tenant isolation, tested", d: "Every query is scoped to the caller’s organisation, and automated tests check that one organisation cannot read another’s documents, files, reports or connections." },
    { t: "Encrypted backups and a disaster-recovery drill", d: "Backups are encrypted (GPG, AES-256). The restore drill verifies the audit chain and the hashes of signed PDFs after restore. The drill has been run in our test environment and will be repeated on production hosting." },
    { t: "Upload checks", d: "File type and size checks on every upload, with malware scanning when the scanner is enabled in the deployment." },
  ] },
  { area: "Signing integrity", items: [
    { t: "Hash-chained audit trail", d: "Every significant event is appended to a hash-chained log; altering an earlier entry breaks the chain and is detected." },
    { t: "Frozen, hashed documents", d: "The revision is frozen and hashed when sent; the signed PDF is hashed and can be verified later. Signing links are random, stored hashed, single use and expiring." },
    { t: "Server-side pricing", d: "Totals are always recalculated by the server; a buyer cannot alter a price in the browser, and out-of-policy changes are blocked until approved." },
  ] },
  { area: "Platform", items: [
    { t: "Outbound request protection", d: "Webhooks and integration calls to private or internal network addresses are blocked." },
    { t: "Exactly-once side effects", d: "Idempotency keys on mutating API calls, exactly-once email delivery and idempotent payment checkout." },
    { t: "AI and MCP boundaries", d: "AI answers must cite documents the user can read. MCP tools act only with an API key’s permissions and need explicit confirmation for sending, approving or deleting." },
    { t: "Dependency scanning", d: "Dependencies are scanned for known vulnerabilities; findings and fixes are tracked in our security review." },
  ] },
];

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Trust centre" title="Security & trust" lead="What is implemented and tested today, and — just as plainly — what is not in place yet." />
      <section className="section tight">
        <div className="wrap">
          <div className="notice" role="note" aria-labelledby="not-yet">
            <h2 id="not-yet" style={{ fontSize: "1.3rem", fontFamily: "var(--font)", fontWeight: 700 }}>What we do not have yet</h2>
            <ul className="mb-0">
              <li><strong>No SOC 2 or ISO 27001 certification.</strong> We do not claim any security or compliance certification.</li>
              <li><strong>No independent penetration test yet.</strong> Our reviews so far are internal code review and automated dependency scanning.</li>
              <li><strong>Simple electronic signatures (SES) only.</strong> Advanced (AES) and qualified (QES) electronic signatures are not offered.</li>
              <li><strong>Integrations are not yet verified with live provider accounts.</strong> See <Link href="/integrations/">integration status</Link>.</li>
              <li><strong>Legal documents are drafts</strong> pending qualified legal review, including the <Link href="/privacy/">privacy notice</Link> and <Link href="/terms/">terms</Link>.</li>
            </ul>
          </div>
        </div>
      </section>
      {CONTROLS.map((c, i) => (
        <section key={c.area} className={`section tight${i % 2 === 0 ? " alt" : ""}`} aria-labelledby={`ctl-${i}`}>
          <div className="wrap">
            <SectionHead title={c.area} id={`ctl-${i}`} />
            <div className="grid g2">{c.items.map((it) => <div key={it.t} className="card"><h3 style={{ fontSize: "1.1rem" }}>{it.t}</h3><p className="small mb-0">{it.d}</p></div>)}</div>
          </div>
        </section>
      ))}
      <section className="section" aria-labelledby="sso">
        <div className="wrap split">
          <div>
            <h2 id="sso">Single sign-on and security policy</h2>
            <p>Business-plan organisations can connect an identity provider over OIDC or SAML 2.0, create accounts on first sign-in, require SSO for chosen email domains and set an IP allow-list, required MFA and session length.</p>
          </div>
          <Shot id="sso-settings" />
        </div>
      </section>
      <section className="section alt" aria-labelledby="report">
        <div className="wrap narrow">
          <h2 id="report">Report a security issue</h2>
          <p>If you believe you have found a vulnerability, please email <a href={`mailto:${SECURITY_EMAIL}`}>{SECURITY_EMAIL}</a>{SECURITY_EMAIL_IS_PLACEHOLDER && <span className="placeholder-tag">Placeholder — to be configured</span>} with enough detail for us to reproduce it. Please do not access other customers’ data or degrade the service while testing.</p>
          {SECURITY_EMAIL_IS_PLACEHOLDER && <p className="small muted">This address is a placeholder until the security mailbox is configured. Until then, use the <Link href="/contact/">contact form</Link> and mark your message “Security”.</p>}
          <p className="small muted">Data processing agreements and GDPR documentation are being prepared with legal review. Ask us via the <Link href="/contact/">contact form</Link> for the current status.</p>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
