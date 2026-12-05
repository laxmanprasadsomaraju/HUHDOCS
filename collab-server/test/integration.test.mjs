// Live integration test: API + PostgreSQL + this collab server must be running.
// Env: API_URL (default http://localhost:8080), COLLAB_URL (default ws://localhost:1234), RUN_COLLAB_IT=1
import { test, before } from "node:test";
import assert from "node:assert/strict";
import * as Y from "yjs";
import WebSocket from "ws";
import { HocuspocusProvider, HocuspocusProviderWebsocket } from "@hocuspocus/provider";
import { fragmentToJSON } from "../lib.mjs";

const API = process.env.API_URL || "http://localhost:8080";
const WS = process.env.COLLAB_URL || "ws://localhost:1234";
const PW = "WigmoreDemo2025!";
const skip = process.env.RUN_COLLAB_IT !== "1" && "set RUN_COLLAB_IT=1 with API and collab server running";
const sleep = ms => new Promise(r => setTimeout(r, ms));
async function until(fn, ms = 8000) { const t = Date.now(); while (Date.now() - t < ms) { if (await fn()) return true; await sleep(100); } return false; }

async function session(email) {
  const r = await fetch(`${API}/api/v1/auth/login`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ email, password: PW }) });
  assert.equal(r.status, 200, `login ${email}`);
  const cookies = r.headers.getSetCookie().map(c => c.split(";")[0]); const csrf = cookies.find(c => c.startsWith("wd_csrf="))?.split("=")[1];
  return async (method, path, body) => { const x = await fetch(`${API}/api/v1${path}`, { method, headers: { cookie: cookies.join("; "), "x-csrf-token": decodeURIComponent(csrf || ""), "content-type": "application/json" }, body: body ? JSON.stringify(body) : undefined }); const t = await x.text(); return { status: x.status, body: t ? JSON.parse(t) : null }; };
}
function connect(docId, ticket) {
  const doc = new Y.Doc(); const ws = new HocuspocusProviderWebsocket({ url: WS, WebSocketPolyfill: WebSocket, maxAttempts: 1 });
  const state = { synced: false, failed: null, closed: null };
  const p = new HocuspocusProvider({ websocketProvider: ws, name: docId, document: doc, token: ticket, onSynced: () => { state.synced = true; }, onAuthenticationFailed: e => { state.failed = e.reason || "failed"; }, onClose: e => { state.closed = e?.event?.code ?? true; } });
  p.attach?.();
  return { doc, p, ws, state, text: () => JSON.stringify(fragmentToJSON(doc)), para: () => doc.getXmlFragment("default").get(0).get(0), close: () => { p.destroy(); ws.destroy(); } };
}

let owner, manager, docId;
before(async () => { if (skip) return; owner = await session("demo@wigmore.dev"); manager = await session("manager@wigmore.dev");
  docId = (await owner("POST", "/documents", { title: `collab-it ${Date.now()}`, content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "base" }] }] } })).body.id; });

test("rejects a forged or missing ticket", { skip }, async () => {
  const c = connect(docId, "forged.ticket"); await until(() => c.state.failed); assert.ok(c.state.failed); assert.equal(c.state.synced, false); c.close();
});
test("ticket for another document cannot open this one", { skip }, async () => {
  const other = (await owner("POST", "/documents", { title: "other" })).body.id; const t = (await owner("POST", `/documents/${other}/collab-ticket`)).body.ticket;
  const c = connect(docId, t); await until(() => c.state.failed); assert.ok(c.state.failed); c.close();
});
test("two users edit simultaneously and converge; state persists to the API", { skip }, async () => {
  const a = connect(docId, (await owner("POST", `/documents/${docId}/collab-ticket`)).body.ticket);
  const b = connect(docId, (await manager("POST", `/documents/${docId}/collab-ticket`)).body.ticket);
  assert.ok(await until(() => a.state.synced && b.state.synced), "both synced");
  assert.match(a.text(), /base/);
  a.para().insert(0, "A-"); b.para().insert(4, "-B");
  assert.ok(await until(() => a.text() === b.text() && a.text().includes("A-") && a.text().includes("-B")), "converged");
  assert.ok(await until(async () => JSON.stringify((await owner("GET", `/documents/${docId}`)).body.content).includes("A-base-B") || JSON.stringify((await owner("GET", `/documents/${docId}`)).body.content).includes("A-") , 12000), "persisted via API");
  a.close(); b.close();
});
test("a reconnecting client receives the persisted state", { skip }, async () => {
  await sleep(2500);
  const c = connect(docId, (await owner("POST", `/documents/${docId}/collab-ticket`)).body.ticket); assert.ok(await until(() => c.state.synced)); assert.match(c.text(), /A-/); c.close();
});
test("viewer-role user is read-only: their edits are not applied", { skip }, async () => {
  // demote manager to viewer
  const members = (await owner("GET", "/members")).body; const m = (members.items || members).find(x => x.email === "manager@wigmore.dev");
  assert.equal((await owner("PUT", `/members/${m.user_id || m.id}`, { role: "viewer" })).status < 300, true);
  try {
    const owner1 = connect(docId, (await owner("POST", `/documents/${docId}/collab-ticket`)).body.ticket);
    const v = connect(docId, (await manager("POST", `/documents/${docId}/collab-ticket`)).body.ticket);
    assert.ok(await until(() => owner1.state.synced && v.state.synced));
    v.para().insert(0, "VIEWER-");
    await sleep(1500); assert.doesNotMatch(owner1.text(), /VIEWER-/);
    owner1.close(); v.close();
  } finally { await owner("PUT", `/members/${m.user_id || m.id}`, { role: "manager" }); }
});
test("write access revoked on an open connection (document sent for approval)", { skip }, async () => {
  const a = connect(docId, (await owner("POST", `/documents/${docId}/collab-ticket`)).body.ticket);
  const b = connect(docId, (await manager("POST", `/documents/${docId}/collab-ticket`)).body.ticket);
  assert.ok(await until(() => a.state.synced && b.state.synced));
  assert.equal((await owner("POST", `/documents/${docId}/request-approval`, {})).status, 200);
  await sleep(6500); // > COLLAB_RECHECK_MS
  b.para().insert(0, "LATE-"); await sleep(1500);
  assert.doesNotMatch(a.text(), /LATE-/, "edit after lock must not propagate");
  const saved = JSON.stringify((await owner("GET", `/documents/${docId}`)).body.content); assert.doesNotMatch(saved, /LATE-/);
  a.close(); b.close();
});
test("external REST edit is pushed into the live session", { skip }, async () => {
  const d2 = (await owner("POST", "/documents", { title: "reseed", content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "one" }] }] } })).body.id;
  const a = connect(d2, (await owner("POST", `/documents/${d2}/collab-ticket`)).body.ticket); assert.ok(await until(() => a.state.synced));
  a.para().insert(3, " two"); await sleep(3000);
  const cur = (await owner("GET", `/documents/${d2}`)).body;
  assert.equal((await owner("PUT", `/documents/${d2}`, { content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "restored by REST" }] }] }, base_revision: cur.revision })).status, 200);
  assert.ok(await until(() => a.text().includes("restored by REST"), 10000), "reseeded");
  a.close();
});
