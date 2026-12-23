"use client";
import React, { createContext, useContext, useEffect, useMemo, useState } from "react";
import { BillingBanner } from "@/components/Billing";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { LifeBuoy, Megaphone, Palette, FileSignature, Home, FileText, LayoutTemplate, Library, Users, Building2, Package, Receipt, ScrollText, DoorOpen, ClipboardList, Workflow, BarChart3, Plug, Code2, Settings, ShieldCheck, Search, Bell, Moon, Sun, ChevronsUpDown, LogOut, Plus, Check , Sparkles , Menu as MenuIcon } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi } from "./ui";

export const NAV = [
  { section: "Workspace", items: [
    { href: "/", label: "Home", icon: Home, key: "g h" }, { href: "/documents", label: "Documents", icon: FileText, key: "g d" }, { href: "/quick-sign", label: "Quick Sign", icon: FileSignature, key: "g s" }, { href: "/templates", label: "Templates", icon: LayoutTemplate, key: "g t" }, { href: "/library", label: "Content Library", icon: Library } ] },
  { section: "Customers", items: [ { href: "/contacts", label: "Contacts", icon: Users, key: "g c" }, { href: "/companies", label: "Companies", icon: Building2 } ] },
  { section: "Marketing", items: [ { href: "/campaigns", label: "Campaigns", icon: Megaphone, key: "g m" }, { href: "/brand", label: "Brand kit", icon: Palette } ] },
  { section: "Revenue", items: [ { href: "/products", label: "Product Catalogue", icon: Package }, { href: "/quotes", label: "Quotes", icon: Receipt, key: "g q" }, { href: "/contracts", label: "Contracts", icon: ScrollText }, { href: "/deal-rooms", label: "Deal Rooms", icon: DoorOpen } ] },
  { section: "Automate", items: [ { href: "/forms", label: "Forms", icon: ClipboardList }, { href: "/workflows", label: "Workflows", icon: Workflow }, { href: "/reports", label: "Reports", icon: BarChart3, key: "g r" }, { href: "/assistant", label: "AI Assistant", icon: Sparkles } ] },
  { section: "Platform", items: [ { href: "/integrations", label: "Integrations", icon: Plug }, { href: "/developer", label: "Developer Centre", icon: Code2 }, { href: "/settings", label: "Settings", icon: Settings }, { href: "/help", label: "Help centre", icon: LifeBuoy }, { href: "/admin", label: "Administration", icon: ShieldCheck } ] },
];

const MeCtx = createContext<any>(null);
export const useMe = () => useContext(MeCtx);

export function Shell({ children }: { children: React.ReactNode }) {
  const path = usePathname(); const router = useRouter();
  const { data: me } = useApi<any>("/auth/me");
  const [cmd, setCmd] = useState(false); const [notif, setNotif] = useState(false); const [orgs, setOrgs] = useState(false);
  const [theme, setTheme] = useState<string>("light");
  useEffect(() => { const t = localStorage.getItem("wd-theme") || "light"; setTheme(t); document.documentElement.dataset.theme = t; }, []);
  const toggleTheme = () => { const t = theme === "dark" ? "light" : "dark"; setTheme(t); localStorage.setItem("wd-theme", t); document.documentElement.dataset.theme = t; };
  useEffect(() => {
    let seq = "";
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName; const typing = tag === "INPUT" || tag === "TEXTAREA" || (e.target as HTMLElement)?.isContentEditable;
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") { e.preventDefault(); setCmd(c => !c); return; }
      if (typing) return;
      if (e.key === "/") { e.preventDefault(); setCmd(true); return; }
      seq = (seq + " " + e.key.toLowerCase()).trim().split(" ").slice(-2).join(" ");
      for (const g of NAV) for (const it of g.items) if ((it as any).key === seq) { router.push(it.href); seq = ""; }
      if (e.key === "n" && !e.metaKey) { /* n = new document */ api("/documents", { body: { title: "Untitled document" } }).then((d: any) => router.push(`/documents/${d.id}`)); }
    };
    window.addEventListener("keydown", onKey); return () => window.removeEventListener("keydown", onKey);
  }, [router]);
  const crumbs = useMemo(() => {
    const parts = path.split("/").filter(Boolean); const all = NAV.flatMap(g => g.items);
    return [{ href: "/", label: me?.organization?.name || "Wigmore Doc" }, ...parts.map((p, i) => { const href = "/" + parts.slice(0, i + 1).join("/"); const item = all.find(x => x.href === href); return { href, label: item?.label || (p.length > 20 ? "Detail" : p.replace(/-/g, " ")) }; })];
  }, [path, me]);
  const [drawer, setDrawer] = useState(false);
  const logout = async () => { await api("/auth/logout", { body: {} }); router.push("/login"); };
  return <MeCtx.Provider value={me}><div className={`shell${drawer ? " drawer-open" : ""}`} data-testid="app-shell">
    {drawer && <div className="drawer-scrim" onClick={() => setDrawer(false)} aria-hidden />}
    <aside className="sidebar" onClick={e => { if ((e.target as HTMLElement).closest("a")) setDrawer(false); }}>
      <div className="brand"><div className="brand-mark">W</div><div className="brand-name">Wigmore Doc</div></div>
      <button className="org-switch" onClick={() => setOrgs(true)} aria-label="Switch organisation"><div className="grow"><div className="ellipsis" style={{ fontWeight: 600 }}>{me?.organization?.name || "…"}</div><div className="tiny muted">{me?.role} · {me?.organization?.plan_id} plan</div></div><ChevronsUpDown size={14} className="muted" /></button>
      {NAV.map(g => <div key={g.section}><div className="nav-section">{g.section}</div>{g.items.map(it => { const Icon = it.icon; const active = it.href === "/" ? path === "/" : path.startsWith(it.href); return <Link key={it.href} href={it.href} className={`nav-item ${active ? "active" : ""}`}><Icon />{it.label}</Link>; })}</div>)}
      <div style={{ marginTop: "auto", padding: "12px 6px 4px" }} className="row between"><div className="grow"><div className="small ellipsis" style={{ fontWeight: 500 }}>{me?.user?.name}</div><div className="tiny muted ellipsis">{me?.user?.email}</div></div><button className="btn ghost icon" onClick={logout} aria-label="Sign out" title="Sign out"><LogOut size={14} /></button></div>
    </aside>
    <div className="main">
      <header className="topbar">
        <button className="btn ghost icon mobile-only" aria-label="Open menu" aria-expanded={drawer} onClick={() => setDrawer(!drawer)}><MenuIcon size={18} /></button>
        <nav className="crumbs" aria-label="Breadcrumb">{crumbs.map((c, i) => <React.Fragment key={c.href}>{i > 0 && <span className="faint">/</span>}{i === crumbs.length - 1 ? <span className="cur" style={{ textTransform: i ? "capitalize" : "none" }}>{c.label}</span> : <Link href={c.href}>{c.label}</Link>}</React.Fragment>)}</nav>
        <button className="search-trigger" onClick={() => setCmd(true)}><Search size={14} /> <span className="grow" style={{ textAlign: "left" }}>Search or jump to…</span><span className="kbd">⌘K</span></button>
        <button className="btn ghost icon" onClick={toggleTheme} aria-label="Toggle theme">{theme === "dark" ? <Sun size={15} /> : <Moon size={15} />}</button>
        <button className="btn ghost icon" onClick={() => setNotif(true)} aria-label="Notifications"><Bell size={15} /></button>
      </header>
      <BillingBanner />
      {children}
    </div>
    {cmd && <CommandPalette onClose={() => setCmd(false)} />}
    {notif && <Notifications onClose={() => setNotif(false)} />}
    {orgs && me && <OrgSwitcher me={me} onClose={() => setOrgs(false)} />}
  </div></MeCtx.Provider>;
}

function CommandPalette({ onClose }: { onClose: () => void }) {
  const router = useRouter(); const [q, setQ] = useState(""); const [hits, setHits] = useState<any[]>([]); const [i, setI] = useState(0);
  const actions = [ { label: "New document", run: async () => { const d: any = await api("/documents", { body: { title: "Untitled document" } }); router.push(`/documents/${d.id}`); } }, { label: "New quote", run: () => router.push("/quotes/new") }, { label: "Import a contract", run: () => router.push("/contracts?import=1") }, { label: "Create a form", run: () => router.push("/forms") } ];
  const pages = NAV.flatMap(g => g.items).map(it => ({ label: `Go to ${it.label}`, run: () => router.push(it.href) }));
  useEffect(() => { if (q.length < 2) { setHits([]); return; } const t = setTimeout(() => api(`/search?q=${encodeURIComponent(q)}`).then(setHits).catch(() => {}), 140); return () => clearTimeout(t); }, [q]);
  const route = (h: any) => ({ document: `/documents/${h.id}`, contact: `/contacts?id=${h.id}`, company: `/companies/${h.id}`, template: `/templates?id=${h.id}`, contract: `/contracts/${h.id}`, quote: `/quotes/${h.id}`, product: `/products` } as any)[h.type];
  const list = [...hits.map(h => ({ label: h.label, meta: h.type, run: () => router.push(route(h)) })), ...[...actions, ...pages].filter(a => a.label.toLowerCase().includes(q.toLowerCase()))].slice(0, 30);
  const go = (n: number) => { const a = list[n]; if (a) { a.run(); onClose(); } };
  return <div className="overlay" onMouseDown={e => e.target === e.currentTarget && onClose()}><div className="modal cmdk" role="dialog" aria-label="Command palette">
    <input autoFocus placeholder="Search documents, contacts, quotes… or type a command" value={q} onChange={e => { setQ(e.target.value); setI(0); }}
      onKeyDown={e => { if (e.key === "ArrowDown") { e.preventDefault(); setI(x => Math.min(x + 1, list.length - 1)); } if (e.key === "ArrowUp") { e.preventDefault(); setI(x => Math.max(x - 1, 0)); } if (e.key === "Enter") go(i); if (e.key === "Escape") onClose(); }} />
    <div className="cmdk-list">{hits.length > 0 && <div className="cmdk-group">Results</div>}
      {list.map((a: any, n) => <div key={n} className={`cmdk-item ${n === i ? "on" : ""}`} onMouseEnter={() => setI(n)} onClick={() => go(n)}><span className="grow">{a.label}</span>{a.meta && <span className="tag">{a.meta}</span>}</div>)}
      {list.length === 0 && <div className="empty small">No matches</div>}
      <div className="row tiny muted" style={{ padding: "8px 10px", borderTop: "1px solid var(--line)", marginTop: 6 }}><span className="kbd">↑↓</span> navigate <span className="kbd">↵</span> open <span className="kbd">g</span>+<span className="kbd">d</span> documents <span className="kbd">n</span> new document</div>
    </div></div></div>;
}

function Notifications({ onClose }: { onClose: () => void }) {
  const { data, reload } = useApi<any[]>("/notifications");
  return <><div className="overlay" style={{ background: "transparent" }} onMouseDown={onClose} /><aside className="drawer" aria-label="Notifications">
    <div className="panel-head"><strong>Notifications</strong><button className="btn sm" onClick={async () => { await api("/notifications/read-all", { body: {} }); reload(); }}><Check size={13} /> Mark all read</button></div>
    <div style={{ overflow: "auto", padding: 8 }}>{(data || []).length === 0 && <div className="empty small">You're all caught up.</div>}
      {(data || []).map(n => <Link key={n.id} href={n.link || "#"} onClick={onClose} className="cmdk-item" style={{ alignItems: "flex-start", opacity: n.read_at ? .6 : 1 }}><div className="grow"><div style={{ fontWeight: 600 }}>{n.title}</div><div className="small muted">{n.body}</div></div><span className="tiny faint">{ago(n.created_at)}</span></Link>)}</div>
  </aside></>;
}

function OrgSwitcher({ me, onClose }: { me: any; onClose: () => void }) {
  return <div className="overlay" onMouseDown={e => e.target === e.currentTarget && onClose()}><div className="modal" style={{ width: 380 }}>
    <div className="modal-head"><strong>Switch organisation</strong></div>
    <div className="cmdk-list">{me.organizations.map((o: any) => <div key={o.id} className="cmdk-item" onClick={async () => { await api("/auth/switch", { body: { org_id: o.id } }); window.location.href = "/"; }}><div className="brand-mark" style={{ width: 22, height: 22, fontSize: 12 }}>{o.name[0]}</div><div className="grow"><div style={{ fontWeight: 500 }}>{o.name}</div><div className="tiny muted">{o.role}</div></div>{o.id === me.organization.id && <Check size={14} />}</div>)}
      <Link href="/register?new_org=1" className="cmdk-item"><Plus size={14} /> Create another organisation</Link></div></div></div>;
}
