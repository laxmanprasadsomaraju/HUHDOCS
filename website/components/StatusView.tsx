"use client";
import { useCallback, useEffect, useState } from "react";
import { STATUS_ENDPOINT } from "@/lib/site";

type Level = "operational" | "degraded" | "down";
type Payload = { status: Level; checked_at: string; components: { name: string; status: Level; detail?: string }[] };
type State = { s: "loading" } | { s: "ok"; data: Payload; fetchedAt: Date } | { s: "unavailable"; why: string };

const LABEL: Record<Level, string> = { operational: "Operational", degraded: "Degraded", down: "Down" };
const CLS: Record<Level, string> = { operational: "b-ok", degraded: "b-warn", down: "b-bad" };
const OVERALL: Record<Level, string> = { operational: "All reported components are operational", degraded: "Some components are degraded", down: "Service disruption" };
const isLevel = (x: unknown): x is Level => x === "operational" || x === "degraded" || x === "down";

function valid(j: unknown): j is Payload {
  const o = j as Payload;
  return !!o && isLevel(o.status) && typeof o.checked_at === "string" && Array.isArray(o.components) && o.components.every((c) => c && typeof c.name === "string" && isLevel(c.status));
}

/** Live status from the app's public status endpoint. Never shows a static "operational". */
export function StatusView() {
  const [st, setSt] = useState<State>({ s: "loading" });
  const load = useCallback(async () => {
    setSt({ s: "loading" });
    const ctrl = new AbortController(); const t = setTimeout(() => ctrl.abort(), 10000);
    try {
      const res = await fetch(STATUS_ENDPOINT, { headers: { Accept: "application/json" }, cache: "no-store", signal: ctrl.signal });
      if (!res.ok) { setSt({ s: "unavailable", why: `The status service responded with ${res.status}.` }); return; }
      const j = await res.json();
      if (!valid(j)) { setSt({ s: "unavailable", why: "The status service returned an unexpected response." }); return; }
      setSt({ s: "ok", data: j, fetchedAt: new Date() });
    } catch {
      setSt({ s: "unavailable", why: "We could not reach the status service." });
    } finally { clearTimeout(t); }
  }, []);
  useEffect(() => { load(); const id = setInterval(load, 60000); return () => clearInterval(id); }, [load]);

  return (
    <div aria-live="polite" data-testid="status-view">
      {st.s === "loading" && <p className="muted" data-state="loading">Checking status…</p>}
      {st.s === "unavailable" && (
        <div className="notice" data-state="unavailable">
          <h2 style={{ fontSize: "1.3rem", fontFamily: "var(--font)", fontWeight: 700 }}>Status unavailable</h2>
          <p>{st.why} This does not tell us whether the service itself is working.</p>
          <button type="button" className="btn sm" onClick={load}>Check again</button>
        </div>
      )}
      {st.s === "ok" && (
        <div data-state="ok">
          <p><span className={`badge ${CLS[st.data.status]}`} data-testid="overall-status">{OVERALL[st.data.status]}</span></p>
          <p className="small muted">Last checked by the service: <time dateTime={st.data.checked_at}>{fmt(st.data.checked_at)}</time></p>
          {st.data.components.length === 0
            ? <p>The status service reported no components.</p>
            : (
              <ul className="status-list" aria-label="Components">
                {st.data.components.map((c) => (
                  <li key={c.name}>
                    <div><strong>{c.name}</strong>{c.detail && <div className="small muted">{c.detail}</div>}</div>
                    <span className={`badge ${CLS[c.status]}`}>{LABEL[c.status]}</span>
                  </li>
                ))}
              </ul>
            )}
          <div className="btn-row mt-16"><button type="button" className="btn sm" onClick={load}>Refresh</button></div>
        </div>
      )}
    </div>
  );
}

function fmt(iso: string) {
  const d = new Date(iso);
  return isNaN(d.getTime()) ? iso : d.toLocaleString("en-IE", { dateStyle: "medium", timeStyle: "short" });
}
