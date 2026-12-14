// Wigmore Doc collaboration server (Hocuspocus 4 + Yjs, MIT).
// Security model:
//  * A browser connects with a short-lived ticket minted by the API for ONE document.
//  * Every connection is authorised by the API (/internal/collab/authorize), never locally.
//  * Rights are re-checked every RECHECK_MS for every open connection: losing write makes the
//    connection read-only (Hocuspocus then drops its updates); losing read closes it. A document
//    that leaves `draft` (approval, sending, signing, void) becomes read-only for everyone.
//  * Persistence goes through the API, which refuses stores for non-draft documents.
//  * Edits made outside the collaborative session (REST save, version restore, AI/MCP) clear
//    the stored Yjs state; the server notices and re-seeds the live document from JSON.
import { Server } from "@hocuspocus/server";
import * as Y from "yjs";
import { seedFragment, fragmentToJSON } from "./lib.mjs";

const API = (process.env.API_URL || "http://localhost:8080").replace(/\/$/, "");
const SECRET = (process.env.COLLAB_SECRET_FILE ? (await import("node:fs")).readFileSync(process.env.COLLAB_SECRET_FILE, "utf8").trim() : process.env.COLLAB_SECRET) || "";
const PORT = Number(process.env.COLLAB_PORT || process.env.PORT || 1234);
const RECHECK_MS = Number(process.env.COLLAB_RECHECK_MS || 5000);
if (SECRET.length < 16) { console.error("COLLAB_SECRET (>= 16 chars) is required"); process.exit(1); }

const log = (msg, extra = {}) => console.log(JSON.stringify({ ts: new Date().toISOString(), msg, ...extra }));
async function api(method, path, body) {
  const r = await fetch(API + path, { method, headers: { "content-type": "application/json", "x-collab-secret": SECRET }, body: body ? JSON.stringify(body) : undefined });
  const t = await r.text(); let j = null; try { j = t ? JSON.parse(t) : null; } catch { j = { raw: t }; }
  return { status: r.status, body: j };
}

const meta = new Map(); // documentName -> { org_id, revision, editors:Set<userId>, reseeding }

export const server = new Server({
  port: PORT, name: "wigmore-collab", quiet: true, debounce: Number(process.env.COLLAB_DEBOUNCE_MS || 1500), maxDebounce: 10000, timeout: 30000,
  async onAuthenticate({ token, documentName, connectionConfig }) {
    const r = await api("POST", "/api/v1/internal/collab/authorize", { ticket: token, document_name: documentName });
    if (r.status !== 200 || !r.body?.read) { log("auth.denied", { documentName, status: r.status }); throw new Error("not authorised"); }
    connectionConfig.readOnly = !r.body.write;
    log("auth.ok", { documentName, user: r.body.user?.id, write: r.body.write });
    return { user: r.body.user, org_id: r.body.org_id, document_id: r.body.document_id };
  },
  async onLoadDocument({ document, documentName, context }) {
    const r = await api("GET", `/api/v1/internal/collab/documents/${documentName}?org_id=${context.org_id}`);
    if (r.status !== 200) throw new Error(`load failed ${r.status}`);
    if (r.body.ydoc) Y.applyUpdate(document, Buffer.from(r.body.ydoc, "base64"));
    else seedFragment(document, r.body.content);
    meta.set(documentName, { org_id: context.org_id, revision: r.body.revision, editors: new Set(), status: r.body.status });
    return document;
  },
  async onChange({ documentName, context, transactionOrigin }) {
    const m = meta.get(documentName); if (m && context?.user?.id && transactionOrigin !== "seed") m.editors.add(context.user.id);
  },
  async onStoreDocument({ documentName, document }) {
    const m = meta.get(documentName); if (!m || m.editors.size === 0) return; // nothing user-authored to persist
    const r = await api("PUT", `/api/v1/internal/collab/documents/${documentName}`, { org_id: m.org_id, content: fragmentToJSON(document), ydoc: Buffer.from(Y.encodeStateAsUpdate(document)).toString("base64"), editors: [...m.editors] });
    if (r.status === 200) { m.revision = r.body.revision; m.editors.clear(); log("store.ok", { documentName, revision: m.revision }); document.broadcastStateless(JSON.stringify({ type: "stored", revision: m.revision, at: Date.now() })); }
    else log("store.refused", { documentName, status: r.status, body: r.body });
  },
  async afterUnloadDocument({ documentName }) { meta.delete(documentName); },
});

async function recheck() {
  for (const [name, doc] of server.hocuspocus.documents) {
    const m = meta.get(name);
    for (const conn of doc.getConnections()) {
      const ctx = conn.context; if (!ctx?.user) continue;
      const r = await api("POST", "/api/v1/internal/collab/authorize", { document_id: ctx.document_id, org_id: ctx.org_id, user_id: ctx.user.id });
      if (r.status !== 200 || !r.body?.read) { log("revoked.read", { name, user: ctx.user.id }); conn.close({ code: 4403, reason: "access revoked" }); continue; }
      const ro = !r.body.write;
      if (conn.readOnly !== ro) { conn.readOnly = ro; try { conn.sendStateless(JSON.stringify({ type: "access", write: !ro, status: r.body.status })); } catch { /* connection closing */ } log(ro ? "revoked.write" : "granted.write", { name, user: ctx.user.id, status: r.body.status }); }
      // Edits made outside collaboration (REST/restore/MCP) → reseed once per new revision.
      if (m && r.body.external_change && r.body.revision !== m.revision && !m.reseeding) {
        m.reseeding = true;
        const l = await api("GET", `/api/v1/internal/collab/documents/${name}?org_id=${m.org_id}`);
        if (l.status === 200 && !l.body.ydoc) { seedFragment(doc, l.body.content, "seed"); m.revision = l.body.revision; log("reseeded", { name, revision: m.revision }); }
        m.reseeding = false;
      }
    }
  }
}
setInterval(() => recheck().catch(e => log("recheck.error", { error: String(e) })), RECHECK_MS).unref();

server.listen().then(() => log("listening", { port: PORT, api: API }));
for (const sig of ["SIGTERM", "SIGINT"]) process.on(sig, async () => { log("shutdown", { sig }); await server.destroy(); process.exit(0); });
