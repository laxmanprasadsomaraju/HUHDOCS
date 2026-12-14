"use client";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { FEATURE_LINKS, MAIN_NAV, SIGNIN_URL, TRIAL_URL } from "@/lib/site";

export function Header() {
  const pathname = usePathname() || "/";
  const [open, setOpen] = useState(false);
  useEffect(() => { setOpen(false); }, [pathname]);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);
  const current = (href: string) => (pathname === href || (href !== "/" && pathname.startsWith(href)) ? "page" : undefined);
  return (
    <header className="site-header">
      <div className="wrap">
        <Link href="/" className="brand">
          <span className="brand-mark" aria-hidden="true">W</span>
          <span className="brand-name">Wigmore Doc</span>
        </Link>
        <nav className="nav" aria-label="Main">
          {MAIN_NAV.map((l) => <Link key={l.href} href={l.href} aria-current={current(l.href)}>{l.label}</Link>)}
        </nav>
        <div className="header-actions">
          <a className="btn sm link" href={SIGNIN_URL}>Sign in</a>
          <Link className="btn sm" href="/demo/">Book a demo</Link>
          <a className="btn sm primary" href={TRIAL_URL}>Start free trial</a>
        </div>
        <button type="button" className="menu-btn" aria-expanded={open} aria-controls="mobile-nav" onClick={() => setOpen((o) => !o)}>
          {open ? "Close" : "Menu"}
        </button>
      </div>
      <nav id="mobile-nav" className="mobile-nav" aria-label="Mobile" data-open={open ? "true" : "false"} hidden={!open}>
        <div className="wrap">
          <ul>
            {MAIN_NAV.map((l) => (
              <li key={l.href}>
                <Link href={l.href} aria-current={current(l.href)}>{l.label}</Link>
                {l.href === "/features/" && (
                  <ul className="sub">{FEATURE_LINKS.map((f) => <li key={f.href}><Link href={f.href}>{f.label}</Link></li>)}</ul>
                )}
              </li>
            ))}
            <li><Link href="/migrate-from-pandadoc/">Migrate from PandaDoc</Link></li>
            <li><Link href="/contact/">Contact</Link></li>
            <li><a href={SIGNIN_URL}>Sign in</a></li>
          </ul>
          <div className="btn-row">
            <a className="btn primary" href={TRIAL_URL}>Start free trial</a>
            <Link className="btn" href="/demo/">Book a demo</Link>
          </div>
        </div>
      </nav>
    </header>
  );
}
