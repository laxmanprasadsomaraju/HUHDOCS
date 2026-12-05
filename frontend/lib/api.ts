// Typed fetch wrapper. Uses the HttpOnly session cookie (same-origin via Next rewrites)
// and sends the double-submit CSRF token on state-changing requests.
export class ApiError extends Error { status: number; code: string; constructor(status: number, code: string, message: string) { super(message); this.status = status; this.code = code; } }

function csrf(): string { if (typeof document === "undefined") return ""; const m = document.cookie.match(/(?:^|; )wd_csrf=([^;]+)/); return m ? decodeURIComponent(m[1]) : ""; }

export async function api<T = any>(path: string, opts: { method?: string; body?: any; raw?: boolean; headers?: Record<string, string> } = {}): Promise<T> {
  const method = opts.method || (opts.body !== undefined ? "POST" : "GET");
  const headers: Record<string, string> = { ...(opts.headers || {}) };
  let body: BodyInit | undefined;
  if (opts.body instanceof FormData) body = opts.body; else if (opts.body !== undefined) { headers["content-type"] = "application/json"; body = JSON.stringify(opts.body); }
  if (method !== "GET") headers["x-csrf-token"] = csrf();
  const res = await fetch(`/api/v1${path}`, { method, headers, body, credentials: "same-origin" });
  if (opts.raw) { if (!res.ok) throw new ApiError(res.status, "error", `Request failed (${res.status})`); return res as any; }
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) {
    if (res.status === 401 && typeof window !== "undefined" && !path.startsWith("/auth/") && !path.startsWith("/public/")) window.location.href = "/login?next=" + encodeURIComponent(window.location.pathname);
    throw new ApiError(res.status, data?.error || "error", data?.message || `Request failed (${res.status})`);
  }
  return data as T;
}

export const money = (v: any, cur = "EUR") => { const n = typeof v === "string" ? parseFloat(v) : (v ?? 0); try { return new Intl.NumberFormat("en-IE", { style: "currency", currency: cur || "EUR" }).format(n || 0); } catch { return `${(n || 0).toFixed(2)} ${cur}`; } };
export const fmtDate = (v?: string | null) => v ? new Date(v).toLocaleDateString("en-IE", { day: "numeric", month: "short", year: "numeric" }) : "—";
export const fmtDateTime = (v?: string | null) => v ? new Date(v).toLocaleString("en-IE", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) : "—";
export const ago = (v?: string | null) => { if (!v) return "—"; const s = (Date.now() - new Date(v).getTime()) / 1000; if (s < 60) return "just now"; if (s < 3600) return `${Math.floor(s / 60)}m ago`; if (s < 86400) return `${Math.floor(s / 3600)}h ago`; if (s < 86400 * 30) return `${Math.floor(s / 86400)}d ago`; return fmtDate(v); };
