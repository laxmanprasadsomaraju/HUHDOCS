import Link from "next/link";
import { COMPANY, FOOTER_NAV, PRODUCT, SIGNIN_URL } from "@/lib/site";

export function Footer() {
  return (
    <footer className="site-footer">
      <div className="wrap">
        <div className="footer-grid">
          <div>
            <Link href="/" className="brand">
              <span className="brand-mark" aria-hidden="true">W</span>
              <span className="brand-name">{PRODUCT}</span>
            </Link>
            <p className="muted small mt-16">Quote-to-contract software for Irish and UK SMEs, by {COMPANY}.</p>
            <p className="small"><a href={SIGNIN_URL}>Sign in to Wigmore Doc</a></p>
          </div>
          {FOOTER_NAV.map((col) => (
            <nav key={col.title} aria-label={col.title}>
              <h2>{col.title}</h2>
              <ul>{col.links.map((l) => <li key={l.href}><Link href={l.href}>{l.label}</Link></li>)}</ul>
            </nav>
          ))}
        </div>
        <div className="footer-base">
          <span>© {new Date().getFullYear()} {COMPANY}. {PRODUCT}.</span>
          <span>Prices in EUR, excluding VAT. Signatures are simple electronic signatures (SES).</span>
        </div>
      </div>
    </footer>
  );
}
