import { describe, it, expect, vi, beforeEach } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { api, ApiError, money, ago, fmtDate } from "../lib/api";

const ok = (body: any, status = 200) => new Response(body === null ? "" : JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

describe("api() client", () => {
  beforeEach(() => { vi.restoreAllMocks(); (globalThis as any).document = { cookie: "wd_csrf=tok%2B123; other=x" }; delete (globalThis as any).window; });

  it("GET has no body and no CSRF header", async () => {
    const f = vi.fn(async () => ok({ a: 1 })); (globalThis as any).fetch = f;
    expect(await api("/home")).toEqual({ a: 1 });
    const [url, init] = f.mock.calls[0] as any; expect(url).toBe("/api/v1/home"); expect(init.method).toBe("GET"); expect(init.headers["x-csrf-token"]).toBeUndefined();
  });
  it("POST sends JSON and decoded double-submit CSRF token", async () => {
    const f = vi.fn(async () => ok({ id: "x" }, 201)); (globalThis as any).fetch = f;
    await api("/contacts", { body: { first_name: "A" } });
    const [, init] = f.mock.calls[0] as any; expect(init.method).toBe("POST"); expect(init.headers["content-type"]).toBe("application/json"); expect(init.headers["x-csrf-token"]).toBe("tok+123"); expect(JSON.parse(init.body)).toEqual({ first_name: "A" });
  });
  it("PUT/DELETE also carry CSRF", async () => {
    const f = vi.fn(async () => ok(null)); (globalThis as any).fetch = f;
    await api("/x", { method: "DELETE" }); expect((f.mock.calls[0] as any)[1].headers["x-csrf-token"]).toBe("tok+123");
  });
  it("FormData bodies are not JSON-encoded", async () => {
    const f = vi.fn(async () => ok({})); (globalThis as any).fetch = f; const fd = new FormData(); fd.append("file", new Blob(["x"]), "a.pdf");
    await api("/documents/upload", { body: fd }); const init = (f.mock.calls[0] as any)[1]; expect(init.body).toBe(fd); expect(init.headers["content-type"]).toBeUndefined();
  });
  it("maps error responses to ApiError with status, code and message", async () => {
    (globalThis as any).fetch = vi.fn(async () => ok({ error: "conflict", message: "document is locked" }, 409));
    await expect(api("/documents/1", { method: "PUT", body: {} })).rejects.toMatchObject({ status: 409, code: "conflict", message: "document is locked" });
  });
  it("error without JSON body still yields ApiError", async () => {
    (globalThis as any).fetch = vi.fn(async () => new Response("", { status: 500 }));
    const e = await api("/x").catch(x => x); expect(e).toBeInstanceOf(ApiError); expect(e.status).toBe(500);
  });
  it("401 on app routes redirects to login with next", async () => {
    (globalThis as any).window = { location: { href: "", pathname: "/documents" } };
    (globalThis as any).fetch = vi.fn(async () => ok({ error: "unauthorized", message: "no" }, 401));
    await api("/documents").catch(() => {}); expect((globalThis as any).window.location.href).toBe("/login?next=%2Fdocuments");
  });
  it("401 on public signing routes does NOT redirect", async () => {
    (globalThis as any).window = { location: { href: "", pathname: "/sign/abc" } };
    (globalThis as any).fetch = vi.fn(async () => ok({ error: "unauthorized", message: "expired" }, 401));
    await api("/public/sign/abc").catch(() => {}); expect((globalThis as any).window.location.href).toBe("");
  });
  it("raw mode returns the Response for downloads", async () => {
    (globalThis as any).fetch = vi.fn(async () => new Response("%PDF-1.4", { status: 200 }));
    const r: any = await api("/documents/1/export.pdf", { raw: true }); expect(await r.text()).toBe("%PDF-1.4");
  });
});

describe("formatting helpers (display only — totals come from the CPQ engine)", () => {
  it("money formats EUR decimal strings", () => { expect(money("1234.5")).toMatch(/1,234\.50/); expect(money("1234.5")).toMatch(/€/); });
  it("money handles other currencies and null", () => { expect(money("10", "USD")).toMatch(/10\.00/); expect(money(null)).toMatch(/0\.00/); });
  it("money falls back on unknown currency codes", () => { expect(money("5", "ZZZZ")).toBe("5.00 ZZZZ"); });
  it("ago buckets", () => {
    const now = Date.now(); vi.spyOn(Date, "now").mockReturnValue(now);
    expect(ago(new Date(now - 10_000).toISOString())).toBe("just now");
    expect(ago(new Date(now - 5 * 60_000).toISOString())).toBe("5m ago");
    expect(ago(new Date(now - 3 * 3600_000).toISOString())).toBe("3h ago");
    expect(ago(new Date(now - 2 * 86400_000).toISOString())).toBe("2d ago");
    expect(ago(null)).toBe("—");
  });
  it("fmtDate uses absolute dates", () => { expect(fmtDate("2026-12-03T10:00:00Z")).toMatch(/2026/); expect(fmtDate(null)).toBe("—"); });
});

describe("navigation completeness", () => {
  const root = path.resolve(__dirname, "..");
  const shell = fs.readFileSync(path.join(root, "components/Shell.tsx"), "utf8");
  const hrefs = [...shell.matchAll(/href:\s*"([^"]+)"/g)].map(m => m[1]);
  it("sidebar lists all 17 required sections", () => { expect(hrefs.length).toBeGreaterThanOrEqual(17); });
  for (const h of ["/", "/documents", "/templates", "/library", "/contacts", "/companies", "/products", "/quotes", "/contracts", "/deal-rooms", "/forms", "/workflows", "/reports", "/integrations", "/developer", "/settings", "/admin"]) {
    it(`nav item ${h} has an implemented page`, () => {
      expect(hrefs).toContain(h);
      const p = h === "/" ? "app/(app)/page.tsx" : `app/(app)${h}/page.tsx`;
      expect(fs.existsSync(path.join(root, p))).toBe(true);
    });
  }
  for (const p of ["app/sign/[token]/page.tsx", "app/room/[slug]/page.tsx", "app/f/[slug]/page.tsx", "app/pay/[ref]/page.tsx", "app/(auth)/login/page.tsx", "app/(auth)/register/page.tsx", "app/(auth)/invite/page.tsx"]) {
    it(`public page exists: ${p}`, () => expect(fs.existsSync(path.join(root, p))).toBe(true));
  }
});

describe("security headers config", () => {
  const cfg = fs.readFileSync(path.resolve(__dirname, "../next.config.mjs"), "utf8");
  for (const h of ["X-Frame-Options", "X-Content-Type-Options", "Referrer-Policy"]) it(`sets ${h}`, () => expect(cfg).toContain(h));
});
