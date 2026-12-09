// Response shapes follow each provider's public API reference (links per block).
// Tokens issued by the mock are opaque strings prefixed "mock-"; any bearer that starts with
// "mock-" is accepted, anything else gets 401, so the tests also prove auth headers are sent.
import crypto from "node:crypto";
let seq = 0;
// ── OIDC test identity provider (issuer = {MOCK}/idp.example.test) ──
const oidcKey = crypto.generateKeyPairSync("rsa", { modulusLength: 2048 });
const jwk = { ...oidcKey.publicKey.export({ format: "jwk" }), kid: "mock-kid-1", use: "sig", alg: "RS256" };
const codes = {}; // code -> { nonce, client_id, redirect_uri, challenge, email }
export const oidcUsers = { default: { email: "sso.user@sso-corp.test", name: "Sso User" } };
const b64u = (b) => Buffer.from(b).toString("base64url");
function signJwt(payload, kid = "mock-kid-1", key = oidcKey.privateKey) {
  const h = b64u(JSON.stringify({ alg: "RS256", typ: "JWT", kid })); const p = b64u(JSON.stringify(payload));
  return `${h}.${p}.${crypto.sign("RSA-SHA256", Buffer.from(`${h}.${p}`), key).toString("base64url")}`;
}
const evilKey = crypto.generateKeyPairSync("rsa", { modulusLength: 2048 });
const idv = {};
const tok = (p) => `mock-${p}-${++seq}`;
const bearerOk = (h) => /^(Bearer|Zoho-oauthtoken) mock-/.test(h.authorization || "");
const basicOk = (h) => (h.authorization || "").startsWith("Basic ");
const oauthToken = (extra = {}) => ({ respond: ({ text, headers }) => {
  const f = new URLSearchParams(text);
  const grant = f.get("grant_type");
  if (grant === "authorization_code" && (!f.get("code") || !f.get("code_verifier"))) return { status: 400, body: { error: "invalid_request", error_description: "code and code_verifier required (PKCE)" } };
  if (grant === "authorization_code" && f.get("code") === "bad") return { status: 400, body: { error: "invalid_grant" } };
  if (grant === "refresh_token" && f.get("refresh_token") === "mock-refresh-dead") return { status: 400, body: { error: "invalid_grant" } };
  if (!f.get("client_id") && !basicOk(headers)) return { status: 401, body: { error: "invalid_client" } };
  return { access_token: tok("access"), refresh_token: grant === "refresh_token" ? f.get("refresh_token") : "mock-refresh-1", token_type: "Bearer", expires_in: 3600, ...extra };
}});
const authorize = (host, path) => ({ host, method: "GET", path, respond: ({ url }) => {
  const r = new URL(url.searchParams.get("redirect_uri"));
  if (url.searchParams.get("code_challenge_method") !== "S256") return { status: 400, body: { error: "pkce required" } };
  r.searchParams.set("code", "mock-code-" + (++seq)); r.searchParams.set("state", url.searchParams.get("state"));
  if (host === "appcenter.intuit.com") r.searchParams.set("realmId", "9130350000000001");
  return { redirect: r.toString() };
}});

export const routes = [
  // ── HubSpot (https://developers.hubspot.com/docs/api/crm/contacts)
  authorize("app.hubspot.com", "/oauth/authorize"),
  { host: "api.hubapi.com", method: "POST", path: "/oauth/v1/token", ...oauthToken({ hub_domain: "acme-dev.hubspot.com" }) },
  { host: "api.hubapi.com", method: "DELETE", path: /^\/oauth\/v1\/refresh-tokens\/.+/, respond: () => ({ status: 204, body: "" }) },
  { host: "api.hubapi.com", method: "GET", path: "/crm/v3/objects/contacts", auth: bearerOk, respond: ({ url }) => url.searchParams.get("after") === "2"
      ? { results: [{ id: "103", properties: { email: "ciara@northwind.ie", firstname: "Ciara", lastname: "Walsh", phone: "+353 1 555 0103", jobtitle: "Head of Legal" } }] }
      : { results: [
          { id: "101", properties: { email: "Aoife@Northwind.ie", firstname: "Aoife", lastname: "Byrne", phone: "+353 1 555 0101", jobtitle: "CFO" } },
          { id: "102", properties: { email: "liam@contoso.com", firstname: "Liam", lastname: "Kelly", phone: null, jobtitle: "Procurement" } },
          { id: "199", properties: { email: null, firstname: "No", lastname: "Email" } }],
        paging: { next: { after: "2", link: "https://api.hubapi.com/crm/v3/objects/contacts?after=2" } } } },
  { host: "api.hubapi.com", method: "PATCH", path: /^\/crm\/v3\/objects\/contacts\/[^/]+$/, auth: bearerOk, respond: ({ json, path }) => ({ id: "101", properties: json?.properties, updatedAt: new Date().toISOString(), _path: path }) },

  // ── Salesforce (https://developer.salesforce.com/docs/atlas.en-us.api_rest.meta/api_rest/)
  authorize("login.salesforce.com", "/services/oauth2/authorize"),
  { host: "login.salesforce.com", method: "POST", path: "/services/oauth2/token", respond: (c) => { const r = oauthToken().respond(c); if (r.access_token) { delete r.expires_in; r.instance_url = "https://acme-dev-ed.my.salesforce.com"; r.scope = "api refresh_token"; } return r; } },
  { host: "login.salesforce.com", method: "POST", path: "/services/oauth2/revoke", respond: () => ({ status: 200, body: "" }) },
  { host: "acme-dev-ed.my.salesforce.com", method: "GET", path: "/services/data/v60.0/limits", auth: bearerOk, respond: () => ({ DailyApiRequests: { Max: 15000, Remaining: 14990 } }) },
  { host: "acme-dev-ed.my.salesforce.com", method: "GET", path: "/services/data/v60.0/query", auth: bearerOk, respond: ({ url }) => /WHERE Email = /.test(url.searchParams.get("q"))
      ? { totalSize: 1, done: true, records: [{ attributes: { type: "Contact" }, Id: "0035g00000ABCDe" }] }
      : { totalSize: 2, done: false, nextRecordsUrl: "/services/data/v60.0/query/01gD0000002HU6KIAW-2000", records: [
          { attributes: { type: "Contact" }, Id: "0035g00000ABCDe", Email: "sean@fabrikam.com", FirstName: "Seán", LastName: "Murphy", Phone: "+1 415 555 0110", Title: "VP Sales" }] } },
  { host: "acme-dev-ed.my.salesforce.com", method: "GET", path: "/services/data/v60.0/query/01gD0000002HU6KIAW-2000", auth: bearerOk, respond: () => ({ totalSize: 2, done: true, records: [{ attributes: { type: "Contact" }, Id: "0035g00000ABCDf", Email: "nora@fabrikam.com", FirstName: "Nora", LastName: "Quinn", Phone: null, Title: "Legal Counsel" }] }) },
  { host: "acme-dev-ed.my.salesforce.com", method: "PATCH", path: /^\/services\/data\/v60\.0\/sobjects\/Contact\/\w+$/, auth: bearerOk, respond: () => ({ status: 204, body: "" }) },

  // ── Pipedrive (https://developers.pipedrive.com/docs/api/v1/Persons)
  authorize("oauth.pipedrive.com", "/oauth/authorize"),
  { host: "oauth.pipedrive.com", method: "POST", path: "/oauth/token", ...oauthToken({ api_domain: "https://acme-sandbox.pipedrive.com", scope: "contacts:full" }) },
  { host: "oauth.pipedrive.com", method: "POST", path: "/oauth/revoke", respond: () => ({ status: 200, body: "" }) },
  { host: "acme-sandbox.pipedrive.com", method: "GET", path: "/api/v1/users/me", auth: bearerOk, respond: () => ({ success: true, data: { id: 1, name: "Owner" } }) },
  { host: "acme-sandbox.pipedrive.com", method: "GET", path: "/api/v1/persons", auth: bearerOk, respond: () => ({ success: true, data: [
      { id: 7, first_name: "Maeve", last_name: "Doyle", email: [{ label: "work", value: "maeve@globex.ie", primary: true }], phone: [{ value: "+353 87 555 0107", primary: true }], job_title: "COO" }],
      additional_data: { pagination: { start: 0, limit: 100, more_items_in_collection: false } } }) },
  { host: "acme-sandbox.pipedrive.com", method: "GET", path: "/api/v1/persons/search", auth: bearerOk, respond: () => ({ success: true, data: { items: [{ result_score: 1, item: { id: 7, name: "Maeve Doyle" } }] } }) },
  { host: "acme-sandbox.pipedrive.com", method: "PUT", path: "/api/v1/persons/7", auth: bearerOk, respond: ({ json }) => ({ success: true, data: { id: 7, ...json } }) },

  // ── Zoho CRM v6 (https://www.zoho.com/crm/developer/docs/api/v6/get-records.html)
  authorize("accounts.zoho.com", "/oauth/v2/auth"),
  { host: "accounts.zoho.com", method: "POST", path: "/oauth/v2/token", ...oauthToken({ api_domain: "https://www.zohoapis.eu" }) },
  { host: "accounts.zoho.com", method: "POST", path: "/oauth/v2/token/revoke", respond: () => ({ status: "success" }) },
  { host: "www.zohoapis.eu", method: "GET", path: "/crm/v6/org", auth: bearerOk, respond: () => ({ org: [{ company_name: "Acme EU" }] }) },
  { host: "www.zohoapis.eu", method: "GET", path: "/crm/v6/Contacts", auth: bearerOk, respond: () => ({ data: [{ id: "554023000000310003", Email: "dara@initech.eu", First_Name: "Dara", Last_Name: "Nolan", Phone: "+353 1 555 0199", Title: "Finance Director" }], info: { per_page: 200, count: 1, page: 1, more_records: false } }) },
  { host: "www.zohoapis.eu", method: "GET", path: "/crm/v6/Contacts/search", auth: bearerOk, respond: () => ({ data: [{ id: "554023000000310003" }] }) },
  { host: "www.zohoapis.eu", method: "PUT", path: "/crm/v6/Contacts", auth: bearerOk, respond: ({ json }) => ({ data: [{ code: "SUCCESS", details: { id: json?.data?.[0]?.id }, status: "success" }] }) },

  // ── Google Drive (https://developers.google.com/drive/api/guides/manage-uploads#multipart)
  authorize("accounts.google.com", "/o/oauth2/v2/auth"),
  { host: "oauth2.googleapis.com", method: "POST", path: "/token", ...oauthToken({ scope: "https://www.googleapis.com/auth/drive.file" }) },
  { host: "oauth2.googleapis.com", method: "POST", path: "/revoke", respond: () => ({}) },
  { host: "www.googleapis.com", method: "GET", path: "/drive/v3/about", auth: bearerOk, respond: () => ({ user: { displayName: "Owner", emailAddress: "owner@example.com" } }) },
  { host: "www.googleapis.com", method: "POST", path: "/upload/drive/v3/files", auth: bearerOk, respond: ({ headers, text }) => {
      if (!/^multipart\/related; boundary=/.test(headers["content-type"] || "")) return { status: 400, body: { error: { message: "expected multipart/related" } } };
      if (!text.includes("%PDF")) return { status: 400, body: { error: { message: "no PDF part" } } };
      return { id: "1AbCdEfGhIjKlMnOp", name: JSON.parse(text.split("\r\n\r\n")[1].split("\r\n")[0]).name, webViewLink: "https://drive.google.com/file/d/1AbCdEfGhIjKlMnOp/view" }; } },

  // ── Microsoft identity + Graph (OneDrive / SharePoint)
  authorize("login.microsoftonline.com", "/common/oauth2/v2.0/authorize"),
  { host: "login.microsoftonline.com", method: "POST", path: "/common/oauth2/v2.0/token", ...oauthToken({ scope: "Files.ReadWrite offline_access User.Read" }) },
  { host: "graph.microsoft.com", method: "GET", path: "/v1.0/me", auth: bearerOk, respond: () => ({ id: "u1", displayName: "Owner" }) },
  { host: "graph.microsoft.com", method: "PUT", path: /^\/v1\.0\/(me|sites\/[^/]+)\/drive\/root:\/.+:\/content$/, auth: bearerOk, respond: ({ path, text }) => text.startsWith("%PDF") ? ({ status: 201, body: { id: "01BYE5RZ6QN3ZWBTUFOFD3GSPGOHDJD36K", name: decodeURIComponent(path.split("/").slice(-1)[0].replace(":", "").replace("/content", "")), webUrl: "https://contoso-my.sharepoint.com/personal/owner/Documents/Wigmore%20Doc/file.pdf" } }) : ({ status: 400, body: { error: { code: "invalidRequest" } } }) },

  // ── Dropbox (https://www.dropbox.com/developers/documentation/http/documentation#files-upload)
  authorize("www.dropbox.com", "/oauth2/authorize"),
  { host: "api.dropboxapi.com", method: "POST", path: "/oauth2/token", ...oauthToken({ account_id: "dbid:AAH4f99" }) },
  { host: "api.dropboxapi.com", method: "POST", path: "/2/auth/token/revoke", auth: bearerOk, respond: () => null },
  { host: "api.dropboxapi.com", method: "POST", path: "/2/users/get_current_account", auth: bearerOk, respond: () => ({ account_id: "dbid:AAH4f99", email: "owner@example.com" }) },
  { host: "content.dropboxapi.com", method: "POST", path: "/2/files/upload", auth: bearerOk, respond: ({ headers }) => { const a = JSON.parse(headers["dropbox-api-arg"]); return { id: "id:a4ayc_80_OEAAAAAAAAAXw", name: a.path.split("/").pop(), path_display: a.path, content_hash: "e3b0c442" }; } },

  // ── Slack (https://api.slack.com/methods/chat.postMessage)
  authorize("slack.com", "/oauth/v2/authorize"),
  { host: "slack.com", method: "POST", path: "/api/oauth.v2.access", respond: (c) => { const r = oauthToken().respond(c); if (!r.access_token) return r; return { ok: true, access_token: "mock-xoxb-1", token_type: "bot", scope: "chat:write,channels:read", bot_user_id: "U0KRQLJ9H", team: { id: "T9TK3CUKW", name: "Acme Sandbox" } }; } },
  { host: "slack.com", method: "POST", path: "/api/auth.test", auth: bearerOk, respond: () => ({ ok: true, team: "Acme Sandbox", user: "wigmore" }) },
  { host: "slack.com", method: "POST", path: "/api/auth.revoke", auth: bearerOk, respond: () => ({ ok: true, revoked: true }) },
  { host: "slack.com", method: "POST", path: "/api/chat.postMessage", auth: bearerOk, respond: ({ json }) => json?.channel === "#missing" ? { ok: false, error: "channel_not_found" } : { ok: true, channel: "C123ABC456", ts: "1503435956.000247", message: { text: json?.text } } },
  { host: "hooks.slack.com", method: "POST", path: /^\/services\//, respond: () => ({ status: 200, body: "ok" }) },

  // ── Microsoft Teams incoming webhook / Workflows (adaptive card)
  { host: "acme.webhook.office.com", method: "POST", path: /^\/webhookb2\//, respond: ({ json }) => json?.attachments?.[0]?.contentType === "application/vnd.microsoft.card.adaptive" ? { status: 200, body: "1" } : { status: 400, body: "Bad payload" } },

  // ── PayPal Orders v2 (https://developer.paypal.com/docs/api/orders/v2/)
  { host: "api-m.sandbox.paypal.com", method: "POST", path: "/v1/oauth2/token", auth: basicOk, respond: () => ({ scope: "https://uri.paypal.com/services/payments/payment", access_token: "mock-paypal-access", token_type: "Bearer", app_id: "APP-80W284485P519543T", expires_in: 32400 }) },
  { host: "api-m.sandbox.paypal.com", method: "POST", path: "/v2/checkout/orders", auth: bearerOk, respond: ({ headers, json }) => headers["paypal-request-id"] ? { status: 201, body: { id: "5O190127TN364715T", status: "PAYER_ACTION_REQUIRED", purchase_units: json.purchase_units, links: [{ href: "https://www.sandbox.paypal.com/checkoutnow?token=5O190127TN364715T", rel: "payer-action", method: "GET" }] } } : { status: 400, body: { name: "MISSING_REQUEST_ID" } } },

  // ── QuickBooks Online (https://developer.intuit.com/app/developer/qbo/docs/api/accounting/all-entities/invoice)
  authorize("appcenter.intuit.com", "/connect/oauth2"),
  { host: "oauth.platform.intuit.com", method: "POST", path: "/oauth2/v1/tokens/bearer", ...oauthToken({ x_refresh_token_expires_in: 8726400 }) },
  { host: "developer.api.intuit.com", method: "POST", path: "/v2/oauth2/tokens/revoke", auth: basicOk, respond: () => ({}) },
  { host: "sandbox-quickbooks.api.intuit.com", method: "GET", path: /^\/v3\/company\/\d+\/companyinfo\/\d+$/, auth: bearerOk, respond: () => ({ CompanyInfo: { CompanyName: "Sandbox Company_US_1" } }) },
  { host: "sandbox-quickbooks.api.intuit.com", method: "POST", path: /^\/v3\/company\/\d+\/invoice$/, auth: bearerOk, respond: ({ json }) => (json?.Line?.length && json?.CustomerRef?.value) ? { Invoice: { Id: "130", DocNumber: json.DocNumber, TotalAmt: json.Line.reduce((s, l) => s + l.Amount, 0), Line: json.Line }, time: new Date().toISOString() } : { status: 400, body: { Fault: { Error: [{ Message: "Required param missing" }] } } } },

  // ── Xero Accounting (https://developer.xero.com/documentation/api/accounting/invoices)
  authorize("login.xero.com", "/identity/connect/authorize"),
  { host: "identity.xero.com", method: "POST", path: "/connect/token", ...oauthToken({ scope: "openid offline_access accounting.transactions accounting.contacts" }) },
  { host: "identity.xero.com", method: "POST", path: "/connect/revocation", respond: () => ({}) },
  { host: "api.xero.com", method: "GET", path: "/connections", auth: bearerOk, respond: () => ([{ id: "e1eede29", tenantId: "70784a63-d24b-46a9-a4db-0e70a274b056", tenantType: "ORGANISATION", tenantName: "Demo Company (IE)" }]) },
  { host: "api.xero.com", method: "GET", path: "/api.xro/2.0/Organisation", auth: bearerOk, respond: ({ headers }) => headers["xero-tenant-id"] ? { Organisations: [{ Name: "Demo Company (IE)" }] } : { status: 403, body: { Title: "Forbidden", Detail: "missing xero-tenant-id" } } },
  { host: "api.xero.com", method: "POST", path: "/api.xro/2.0/Invoices", auth: bearerOk, respond: ({ headers, json }) => !headers["xero-tenant-id"] ? { status: 403, body: { Detail: "missing xero-tenant-id" } } : { Invoices: [{ InvoiceID: "243216c5-369e-4056-ac67-05388f86dc81", Type: "ACCREC", Status: "DRAFT", Reference: json.Invoices[0].Reference, LineItems: json.Invoices[0].LineItems }] } },

  // ── BambooHR (https://documentation.bamboohr.com/reference/get-employees-directory-1)
  { host: "api.bamboohr.com", method: "GET", path: /^\/api\/gateway\.php\/[\w-]+\/v1\/meta\/fields$/, auth: basicOk, respond: () => ([{ id: "1", name: "First Name", type: "text" }]) },
  { host: "api.bamboohr.com", method: "GET", path: /^\/api\/gateway\.php\/[\w-]+\/v1\/employees\/directory$/, auth: basicOk, respond: () => ({ fields: [], employees: [
      { id: "123", displayName: "Orla Brennan", firstName: "Orla", lastName: "Brennan", jobTitle: "People Partner", workEmail: "orla@acme.ie", mobilePhone: "+353 86 555 0123", department: "People" },
      { id: "124", displayName: "Tom Ryan", firstName: "Tom", lastName: "Ryan", jobTitle: "Engineer", workEmail: null } ] }) },

  // ── Stripe (https://docs.stripe.com/api/balance)
  { host: "api.stripe.com", method: "GET", path: "/v1/balance", auth: basicOk, respond: () => ({ object: "balance", available: [{ amount: 0, currency: "eur" }], livemode: false }) },

  // ── Twilio Messages (https://www.twilio.com/docs/messaging/api/message-resource#create-a-message-resource)
  { host: "api.twilio.com", method: "POST", path: /^\/2010-04-01\/Accounts\/AC\w+\/Messages\.json$/, auth: basicOk, respond: ({ text }) => { const f = new URLSearchParams(text); if (!/^\+[1-9]\d{7,14}$/.test(f.get("To") || "")) return { status: 400, body: { code: 21211, message: "Invalid 'To' Phone Number", status: 400 } }; return { status: 201, body: { sid: "SM" + "a".repeat(32), status: "queued", to: f.get("To"), body: f.get("Body") } }; } },

  // ── Stripe Identity (https://docs.stripe.com/api/identity/verification_sessions)
  { host: "api.stripe.com", method: "POST", path: "/v1/identity/verification_sessions", auth: basicOk, respond: ({ text }) => { const f = new URLSearchParams(text); idv[ "vs_mock_" + (++seq) ] = { rid: f.get("metadata[recipient_id]"), status: "requires_input" }; const id = "vs_mock_" + seq; return { id, object: "identity.verification_session", status: "requires_input", type: f.get("type"), url: "https://verify.stripe.com/start/test_" + id, metadata: { recipient_id: f.get("metadata[recipient_id]") } }; } },
  { host: "api.stripe.com", method: "POST", path: /^\/__idv\/(vs_mock_\d+)\/(verified|requires_input|canceled)$/, respond: ({ match }) => { if (idv[match[1]]) idv[match[1]].status = match[2]; return { ok: true }; } },
  { host: "api.stripe.com", method: "GET", path: /^\/v1\/identity\/verification_sessions\/(vs_mock_\d+)$/, auth: basicOk, respond: ({ match }) => { const s = idv[match[1]]; if (!s) return { status: 404, body: { error: { code: "resource_missing" } } }; return { id: match[1], status: s.status, metadata: { recipient_id: s.rid }, verified_outputs: s.status === "verified" ? { first_name: "Aoife", last_name: "Byrne", dob: { day: 1, month: 1, year: 1990 } } : null }; } },

  // ── OIDC identity provider (discovery, authorize, token, JWKS) for SSO tests
  { host: "idp.example.test", method: "GET", path: "/.well-known/openid-configuration", respond: ({ headers }) => { const base = `http://${headers.host}/idp.example.test`; return { issuer: base, authorization_endpoint: `${base}/authorize`, token_endpoint: `${base}/token`, jwks_uri: `${base}/jwks`, response_types_supported: ["code"], id_token_signing_alg_values_supported: ["RS256"], code_challenge_methods_supported: ["S256"] }; } },
  { host: "idp.example.test", method: "GET", path: "/jwks", respond: () => ({ keys: [jwk] }) },
  { host: "idp.example.test", method: "GET", path: "/authorize", respond: ({ url }) => { const q = url.searchParams; if (q.get("code_challenge_method") !== "S256" || !q.get("nonce")) return { status: 400, body: { error: "pkce and nonce required" } };
      const code = "oidc-code-" + (++seq); codes[code] = { nonce: q.get("nonce"), client_id: q.get("client_id"), redirect_uri: q.get("redirect_uri"), challenge: q.get("code_challenge"), user: q.get("login_hint") || "default" };
      const r = new URL(q.get("redirect_uri")); r.searchParams.set("code", code); r.searchParams.set("state", q.get("state")); return { redirect: r.toString() }; } },
  { host: "idp.example.test", method: "POST", path: "/token", respond: ({ text, headers }) => { const f = new URLSearchParams(text); const c = codes[f.get("code")]; if (!c) return { status: 400, body: { error: "invalid_grant" } }; delete codes[f.get("code")];
      const v = f.get("code_verifier") || ""; if (crypto.createHash("sha256").update(v).digest("base64url") !== c.challenge) return { status: 400, body: { error: "invalid_grant", error_description: "PKCE verification failed" } };
      const iss = `http://${headers.host}/idp.example.test`; const now = Math.floor(Date.now() / 1000);
      const who = c.user.includes("@") ? { email: c.user, name: c.user.split("@")[0] } : oidcUsers[c.user] || oidcUsers.default;
      let claims = { iss, aud: c.client_id, sub: "sub-" + who.email, email: who.email, email_verified: true, name: who.name, nonce: c.nonce, iat: now, exp: now + 300 };
      let token;
      if (c.user.startsWith("evil-sig")) token = signJwt(claims, "mock-kid-1", evilKey.privateKey);
      else if (c.user.startsWith("expired")) token = signJwt({ ...claims, exp: now - 600, iat: now - 900 });
      else if (c.user.startsWith("wrong-aud")) token = signJwt({ ...claims, aud: "someone-else" });
      else if (c.user.startsWith("bad-nonce")) token = signJwt({ ...claims, nonce: "replayed" });
      else if (c.user.startsWith("unverified")) token = signJwt({ ...claims, email_verified: false });
      else token = signJwt(claims);
      return { access_token: "mock-oidc-access", token_type: "Bearer", expires_in: 300, id_token: token }; } },

  // ── OpenAI-compatible model stub (deterministic) for grounding tests. The real-model check is scripts/verify-ai.sh.
  { host: "llm.local", method: "POST", path: "/v1/chat/completions", respond: ({ json }) => {
      const user = json.messages.find((m) => m.role === "user").content; const q = (user.match(/Question: (.*)/) || [])[1] || "";
      let content;
      if (/liability/i.test(q)) content = "Liability is capped at twelve months of fees paid [S1].";
      else if (/hallucinate/i.test(q)) content = "The contract renews automatically every year and includes free hardware.";
      else if (/ghost/i.test(q)) content = "The fee is 100 EUR [S7].";
      else if (/needs/i.test(user) || /Customer needs/.test(user)) content = '{"users": 40, "support": "prem", "region": "mars"}';
      else content = "NOT_IN_SOURCES";
      return { id: "chatcmpl-mock", object: "chat.completion", model: json.model, choices: [{ index: 0, finish_reason: "stop", message: { role: "assistant", content } }], usage: { prompt_tokens: Math.ceil(user.length / 4), completion_tokens: Math.ceil(content.length / 4) } }; } },
];
