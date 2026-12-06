"use client";
// Real-time collaboration client: Yjs document + Hocuspocus provider authenticated with a
// short-lived API ticket (refreshed on every reconnect). Falls back to REST autosave when the
// collaboration service is not configured or unreachable.
import { useEffect, useState } from "react";
import * as Y from "yjs";
import { HocuspocusProvider } from "@hocuspocus/provider";
import { api } from "@/lib/api";
import type { Collab } from "@/components/Editor";

const COLORS = ["#1f6feb", "#a8834a", "#8250df", "#1a7f37", "#cf222e", "#bf3989", "#0a7ea4", "#9a6700"];
export const colorFor = (id: string) => COLORS[[...id].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORS.length];

export function useCollab(docId: string | undefined, editable: boolean) {
  const [st, setSt] = useState<{ ready: boolean; collab: Collab | null; write: boolean; peers: { clientId: number; name: string; color: string }[]; status: string; unsynced: boolean; dirty: boolean; storedRevision: number | null }>({ ready: false, collab: null, write: false, peers: [], status: "off", unsynced: false, dirty: false, storedRevision: null });
  useEffect(() => {
    if (!docId) return; let provider: HocuspocusProvider | null = null; let dead = false;
    const fallback = setTimeout(() => { if (!dead) setSt(s => s.ready ? s : { ...s, ready: true, collab: null }); }, 4000);
    (async () => {
      let t: any; try { t = await api(`/documents/${docId}/collab-ticket`, { body: {} }); } catch { clearTimeout(fallback); setSt(s => ({ ...s, ready: true, collab: null })); return; }
      if (dead) return;
      const url = !t.url || t.url === "auto" ? `${location.protocol === "https:" ? "wss" : "ws"}://${location.hostname}:1234` : t.url;
      const doc = new Y.Doc();
      // "dirty" = local edits not yet persisted to the API (server broadcasts "stored" after each durable save)
      doc.on("update", (_u: Uint8Array, origin: any) => { if (origin !== provider && !dead) setSt(s => s.dirty ? s : { ...s, dirty: true }); });
      const user = { name: t.user?.name || "Me", color: colorFor(t.user?.id || "x") };
      provider = new HocuspocusProvider({ url, name: docId, document: doc,
        token: async () => (await api(`/documents/${docId}/collab-ticket`, { body: {} })).ticket,
        onSynced: () => { clearTimeout(fallback); if (!dead) setSt(s => ({ ...s, ready: true, collab: { doc, provider, user }, write: !!t.write })); },
        onStatus: ({ status }: any) => setSt(s => ({ ...s, status })),
        onUnsyncedChanges: ({ number }: any) => setSt(s => ({ ...s, unsynced: number > 0 })),
        onStateless: ({ payload }: any) => { try { const m = JSON.parse(payload); if (m.type === "access") setSt(s => ({ ...s, write: !!m.write, status: m.write ? s.status : "locked" })); if (m.type === "stored") setSt(s => ({ ...s, dirty: false, storedRevision: m.revision })); } catch { /* ignore */ } },
        onAuthenticationFailed: () => { clearTimeout(fallback); setSt(s => ({ ...s, ready: true, collab: null })); },
        onAwarenessChange: ({ states }: any) => setSt(s => ({ ...s, peers: states.filter((x: any) => x.user).map((x: any) => ({ clientId: x.clientId, name: x.user.name, color: x.user.color })) })),
      } as any);
      provider.setAwarenessField("user", user);
    })();
    return () => { dead = true; clearTimeout(fallback); provider?.destroy(); };
  }, [docId, editable]);
  return st;
}
